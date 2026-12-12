//! `cargo xtask linear-export` (NXS-427): reads one Linear team read-only through Linear's GraphQL
//! API and writes it as one snapshot, the file `nxs migrate --from-linear` imports.
//!
//! The export only reads: every request is a GraphQL `query`, never a `mutation`. It runs where a
//! key reaches `api.linear.app`: in a cloud session whose proxy adds the key, or on a device with
//! the key in `LINEAR_API_KEY`. The import never reaches the network; it reads this file alone.
//!
//! The snapshot holds every ticket's text, so it is never committed (decided by pm, NXS-427).
//!
//! An issue is read with its labels, relations and comments in one page each. An issue with more
//! than one page of any of them is refused, by name, rather than written in part.

use std::io::Write as _;
use std::process::{Command, Stdio};

use anyhow::{anyhow, bail, Context, Result};
use serde::{Deserialize, Serialize};
use serde_json::{json, Value};

/// What the snapshot's `format` says.
pub const FORMAT: &str = "nexus-flow linear snapshot";
/// The snapshot's version.
pub const VERSION: u32 = 1;
/// Linear's GraphQL endpoint.
pub const ENDPOINT: &str = "https://api.linear.app/graphql";
/// Issues per page. Linear refuses a query above its complexity limit, and the nested
/// connections count for each issue.
const PAGE: u32 = 25;
/// Labels, relations and comments per issue: one page, which holds them all for the NXS team.
const NESTED: u32 = 100;

/// A team's issues, as the import reads them.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Snapshot {
    /// [`FORMAT`].
    pub format: String,
    /// [`VERSION`].
    pub version: u32,
    /// When the export ran, RFC 3339.
    pub exported_at: String,
    /// The Linear workspace's URL key, such as `nocentraldb`.
    pub workspace: String,
    pub team: Team,
    /// In the order Linear's pages gave them.
    pub issues: Vec<Issue>,
}

/// The team the snapshot holds.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Team {
    pub key: String,
    pub name: String,
}

/// One issue.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Issue {
    /// Linear's id.
    pub id: String,
    /// Such as `NXS-427`.
    pub identifier: String,
    pub number: u64,
    pub url: String,
    pub title: String,
    pub description: Option<String>,
    /// Linear's priority: 0 none, 1 urgent, 2 high, 3 medium, 4 low.
    pub priority: u8,
    pub state: State,
    pub labels: Vec<String>,
    pub project: Option<String>,
    /// The parent's identifier.
    pub parent: Option<String>,
    pub assignee: Option<String>,
    pub creator: Option<String>,
    pub created_at: String,
    pub updated_at: String,
    pub completed_at: Option<String>,
    pub canceled_at: Option<String>,
    pub due_date: Option<String>,
    /// The relations this issue holds, each to the issue it names.
    pub relations: Vec<Relation>,
    /// Oldest first, as Linear gives them.
    pub comments: Vec<Comment>,
}

/// An issue's workflow state.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct State {
    pub name: String,
    /// Linear's state type: `backlog`, `unstarted`, `started`, `completed`, `canceled`,
    /// `duplicate` or `triage`.
    #[serde(rename = "type")]
    pub kind: String,
}

/// A relation from the issue that holds it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Relation {
    /// `blocks`, `related`, `duplicate` or `similar`.
    #[serde(rename = "type")]
    pub kind: String,
    /// The related issue's identifier.
    pub related: String,
}

/// A comment.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Comment {
    pub id: String,
    /// The comment it answers.
    pub parent: Option<String>,
    /// The user's or the bot's name.
    pub author: Option<String>,
    pub created_at: String,
    pub body: String,
}

/// How the export reaches Linear's GraphQL endpoint: it posts one request body and returns the
/// answer's body.
pub trait Transport {
    fn post(&mut self, body: &str) -> Result<String>;
}

/// The transport through `curl`, with the key from `LINEAR_API_KEY` when it is set. Without it,
/// the request goes out with no key, for a proxy that adds one. The key and the body reach curl
/// on its standard input, never on its command line.
pub struct CurlTransport {
    key: Option<String>,
}

impl CurlTransport {
    pub fn from_env() -> CurlTransport {
        CurlTransport {
            key: std::env::var("LINEAR_API_KEY")
                .ok()
                .filter(|k| !k.is_empty()),
        }
    }
}

impl Transport for CurlTransport {
    fn post(&mut self, body: &str) -> Result<String> {
        let mut config = String::new();
        config.push_str(&format!("url = \"{ENDPOINT}\"\n"));
        config.push_str("header = \"Content-Type: application/json\"\n");
        if let Some(key) = &self.key {
            config.push_str(&format!("header = \"Authorization: {}\"\n", quoted(key)));
        }
        config.push_str(&format!("data-binary = \"{}\"\n", quoted(body)));
        let mut child = Command::new("curl")
            .args(["--silent", "--show-error", "--config", "-"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .context("run curl")?;
        child
            .stdin
            .take()
            .expect("curl's stdin")
            .write_all(config.as_bytes())
            .context("write curl's config")?;
        let out = child.wait_with_output().context("wait for curl")?;
        if !out.status.success() {
            bail!(
                "curl failed: {}",
                String::from_utf8_lossy(&out.stderr).trim()
            );
        }
        String::from_utf8(out.stdout).context("Linear's answer is not UTF-8")
    }
}

/// `text` inside a double-quoted value of a curl config file.
fn quoted(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c => out.push(c),
        }
    }
    out
}

const TEAM: &str = "query Team($team: String!) {
  organization { urlKey }
  teams(filter: { key: { eq: $team } }) { nodes { id key name } }
}";

const ISSUES: &str = "query Issues($team: String!, $after: String, $first: Int!, $nested: Int!) {
  issues(first: $first, after: $after, includeArchived: true,
         filter: { team: { key: { eq: $team } } }) {
    pageInfo { hasNextPage endCursor }
    nodes {
      id identifier number url title description priority
      state { name type }
      labels(first: $nested) { pageInfo { hasNextPage } nodes { name } }
      project { name }
      parent { identifier }
      assignee { name }
      creator { name }
      createdAt updatedAt completedAt canceledAt dueDate
      relations(first: $nested) { pageInfo { hasNextPage } nodes { type relatedIssue { identifier } } }
      comments(first: $nested) {
        pageInfo { hasNextPage }
        nodes { id parent { id } user { name } botActor { name } createdAt body }
      }
    }
  }
}";

/// Reads the team `team` through `transport`, every issue with its labels, relations and
/// comments, archived issues included; `exported_at` is the time it records.
pub fn export(transport: &mut impl Transport, team: &str, exported_at: &str) -> Result<Snapshot> {
    let data = request(transport, TEAM, json!({ "team": team }))?;
    let workspace = text(&data["organization"]["urlKey"]).unwrap_or_default();
    let found = data["teams"]["nodes"]
        .as_array()
        .and_then(|teams| teams.first())
        .ok_or_else(|| anyhow!("Linear has no team with the key {team}"))?;
    let team_found = Team {
        key: text(&found["key"]).unwrap_or_default(),
        name: text(&found["name"]).unwrap_or_default(),
    };
    let mut issues = Vec::new();
    let mut after: Option<String> = None;
    loop {
        let data = request(
            transport,
            ISSUES,
            json!({ "team": team, "after": after, "first": PAGE, "nested": NESTED }),
        )?;
        let page = &data["issues"];
        for node in page["nodes"].as_array().into_iter().flatten() {
            issues.push(issue(node)?);
        }
        if page["pageInfo"]["hasNextPage"].as_bool() != Some(true) {
            break;
        }
        after = text(&page["pageInfo"]["endCursor"]);
        if after.is_none() {
            bail!("Linear gave a next page without a cursor");
        }
    }
    Ok(Snapshot {
        format: FORMAT.to_owned(),
        version: VERSION,
        exported_at: exported_at.to_owned(),
        workspace,
        team: team_found,
        issues,
    })
}

/// Posts one query and returns its `data`, or the errors Linear answered with.
fn request(transport: &mut impl Transport, query: &str, variables: Value) -> Result<Value> {
    let body = json!({ "query": query, "variables": variables }).to_string();
    let answer = transport.post(&body)?;
    let mut answer: Value = serde_json::from_str(&answer)
        .with_context(|| format!("Linear's answer is not JSON: {}", short(&answer)))?;
    if let Some(errors) = answer.get("errors").and_then(Value::as_array) {
        let messages: Vec<String> = errors
            .iter()
            .map(|e| text(&e["message"]).unwrap_or_else(|| e.to_string()))
            .collect();
        bail!("Linear answered with errors: {}", messages.join("; "));
    }
    match answer.get_mut("data") {
        Some(data) if !data.is_null() => Ok(data.take()),
        _ => bail!(
            "Linear's answer holds no data: {}",
            short(&answer.to_string())
        ),
    }
}

/// One issue node as the snapshot holds it.
fn issue(node: &Value) -> Result<Issue> {
    let identifier =
        text(&node["identifier"]).ok_or_else(|| anyhow!("an issue has no identifier"))?;
    let nodes = |name: &str| -> Result<&Vec<Value>> {
        let connection = &node[name];
        if connection["pageInfo"]["hasNextPage"].as_bool() == Some(true) {
            bail!("{identifier} has more {name} than one page of {NESTED}; the export does not write it in part");
        }
        Ok(connection["nodes"].as_array().map_or(&EMPTY, |v| v))
    };
    let labels = nodes("labels")?
        .iter()
        .filter_map(|l| text(&l["name"]))
        .collect();
    let relations = nodes("relations")?
        .iter()
        .filter_map(|r| {
            Some(Relation {
                kind: text(&r["type"])?,
                related: text(&r["relatedIssue"]["identifier"])?,
            })
        })
        .collect();
    let comments = nodes("comments")?
        .iter()
        .map(|c| Comment {
            id: text(&c["id"]).unwrap_or_default(),
            parent: text(&c["parent"]["id"]),
            author: text(&c["user"]["name"]).or_else(|| text(&c["botActor"]["name"])),
            created_at: text(&c["createdAt"]).unwrap_or_default(),
            body: text(&c["body"]).unwrap_or_default(),
        })
        .collect();
    Ok(Issue {
        id: text(&node["id"]).unwrap_or_default(),
        number: node["number"].as_u64().unwrap_or_default(),
        url: text(&node["url"]).unwrap_or_default(),
        title: text(&node["title"]).unwrap_or_default(),
        description: text(&node["description"]),
        priority: node["priority"].as_u64().unwrap_or_default() as u8,
        state: State {
            name: text(&node["state"]["name"]).unwrap_or_default(),
            kind: text(&node["state"]["type"]).unwrap_or_default(),
        },
        labels,
        project: text(&node["project"]["name"]),
        parent: text(&node["parent"]["identifier"]),
        assignee: text(&node["assignee"]["name"]),
        creator: text(&node["creator"]["name"]),
        created_at: text(&node["createdAt"]).unwrap_or_default(),
        updated_at: text(&node["updatedAt"]).unwrap_or_default(),
        completed_at: text(&node["completedAt"]),
        canceled_at: text(&node["canceledAt"]),
        due_date: text(&node["dueDate"]),
        relations,
        comments,
        identifier,
    })
}

static EMPTY: Vec<Value> = Vec::new();

fn text(value: &Value) -> Option<String> {
    value.as_str().map(str::to_owned)
}

/// The start of `text`, for an error.
fn short(text: &str) -> String {
    text.chars().take(300).collect()
}

/// Exports the team `team` through curl into `out`, and returns a one-line summary.
pub fn run(team: &str, out: &std::path::Path, exported_at: &str) -> Result<String> {
    let snapshot = export(&mut CurlTransport::from_env(), team, exported_at)?;
    let comments: usize = snapshot.issues.iter().map(|i| i.comments.len()).sum();
    let text = serde_json::to_string_pretty(&snapshot)? + "\n";
    std::fs::write(out, text).with_context(|| format!("write {}", out.display()))?;
    Ok(format!(
        "linear-export: {} issues and {comments} comments of {} written to {} (never commit it: it holds every ticket's text)",
        snapshot.issues.len(),
        snapshot.team.key,
        out.display()
    ))
}

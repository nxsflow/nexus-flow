//! The mapping of a Linear snapshot onto RFC 0002's ticket model (NXS-427; decided by pm). It is
//! pure: from the snapshot, the import's tag, the base branch's commits and what the space holds
//! of an earlier import, it computes every change the import writes and the report.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

use nexus_flow_store::members::tags::Tag;
use nexus_flow_store::migration::closed::{self, Base, MovedWork};
use nexus_flow_store::migration::linear::{
    Held, HeldTicket, LinkChange, NewNote, NewTicket, NewWork, WorkKind,
};
use nexus_flow_store::migration::replay::Field;

use super::report::{
    ImportCounts, ImportEntry, ImportReport, ImportState, NotCarried, PlannedTicket, SnapshotInfo,
};
use super::snapshot::{Issue, Snapshot};
use super::text;
use crate::closed_items;

/// Every change an import writes, in the order it writes them: the tickets, then the edges and
/// work links of each ticket, then the notes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Plan {
    pub tickets: Vec<NewTicket>,
    pub links: Vec<LinkChange>,
    pub works: Vec<NewWork>,
    pub notes: Vec<NewNote>,
    /// The report, with `state` `checked`.
    pub report: ImportReport,
}

/// Why the import refuses. A refusal writes nothing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlanError {
    /// `--tag` is no tag: two characters, a lower-case letter and then a letter or a digit
    /// (`not_a_tag`).
    NotATag { tag: String },
    /// A current member of the space holds the tag (`tag_held`).
    TagHeld { tag: String },
    /// A ticket that is not the import of this Linear issue holds the key (`key_taken`).
    KeyTaken { key: String, holder: Option<String> },
    /// An earlier import gave the issue a key with another tag (`tag_differs`).
    TagDiffers { identifier: String, key: String },
}

impl PlanError {
    /// The refusal's code.
    pub fn code(&self) -> &'static str {
        match self {
            PlanError::NotATag { .. } => "not_a_tag",
            PlanError::TagHeld { .. } => "tag_held",
            PlanError::KeyTaken { .. } => "key_taken",
            PlanError::TagDiffers { .. } => "tag_differs",
        }
    }
}

impl fmt::Display for PlanError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PlanError::NotATag { tag } => write!(
                f,
                "{tag} is no tag: a tag is a lower-case letter and then a letter or a digit"
            ),
            PlanError::TagHeld { tag } => write!(
                f,
                "a member of the repository space holds the tag {tag}; choose a tag nobody holds"
            ),
            PlanError::KeyTaken { key, holder } => match holder {
                Some(holder) => write!(f, "the key {key} is held by the ticket of {holder}"),
                None => write!(f, "the key {key} is held by a ticket created in nexus-flow"),
            },
            PlanError::TagDiffers { identifier, key } => write!(
                f,
                "{identifier} was imported as {key}; run the import again with that key's tag"
            ),
        }
    }
}

impl std::error::Error for PlanError {}

/// The prefix that tells a Linear author from a member id, as `v1:` tells a v1 author.
const AUTHOR: &str = "linear:";
/// The author of a comment or issue Linear names nobody for.
const UNKNOWN: &str = "unknown";

/// The keys a team's issues had before, with the same numbers: the NXS team's tickets moved from
/// the workspace nexus-flow, team `NEX`, with their numbers (factory/CONFIG.md).
fn aliases(team: &str) -> &'static [&'static str] {
    match team {
        "NXS" => &["NEX"],
        _ => &[],
    }
}

/// What one issue becomes.
struct Mapped<'a> {
    issue: &'a Issue,
    key: String,
    kind: &'static str,
    status: &'static str,
    resolution: Option<&'static str>,
    priority: Option<i64>,
    labels: Vec<String>,
    /// The parent, when it is carried.
    parent: Option<String>,
    replaced_by: Option<String>,
    held: Option<&'a HeldTicket>,
}

/// The import of `snapshot` with keys of the tag `tag`, into a space that holds `held`, with the
/// commits of `base`.
pub fn plan(snapshot: &Snapshot, tag: &str, base: &Base, held: &Held) -> Result<Plan, PlanError> {
    if tag.parse::<Tag>().is_err() {
        return Err(PlanError::NotATag {
            tag: tag.to_owned(),
        });
    }
    if held.tag_held {
        return Err(PlanError::TagHeld {
            tag: tag.to_owned(),
        });
    }
    let mut issues: Vec<&Issue> = snapshot.issues.iter().collect();
    issues.sort_by_key(|i| i.number);
    let by_identifier: BTreeMap<&str, &Issue> =
        issues.iter().map(|i| (i.identifier.as_str(), *i)).collect();
    let by_number: BTreeMap<u64, &str> = issues
        .iter()
        .map(|i| (i.number, i.identifier.as_str()))
        .collect();
    let parents: BTreeSet<&str> = issues.iter().filter_map(|i| i.parent.as_deref()).collect();
    let team = snapshot.team.key.as_str();
    let mut prefixes = vec![team];
    prefixes.extend_from_slice(aliases(team));

    let mut entries = Vec::new();
    let mut mapped = Vec::with_capacity(issues.len());
    for issue in &issues {
        let m = map(issue, tag, held, &parents, &by_identifier, &mut entries)?;
        mapped.push(m);
    }

    // Edges, by the ticket that holds them, in Linear number order.
    let order = |id: &str| by_identifier.get(id).map_or(u64::MAX, |i| i.number);
    let mut depends_on: BTreeMap<String, BTreeSet<(u64, String)>> = BTreeMap::new();
    let mut mentions: BTreeMap<String, BTreeSet<(u64, String)>> = BTreeMap::new();
    for m in &mapped {
        let issue = m.issue;
        for relation in &issue.relations {
            let target = relation.related.as_str();
            if target == issue.identifier {
                continue;
            }
            if !by_identifier.contains_key(target) {
                entries.push(ImportEntry::OutsideSnapshot {
                    ticket: issue.identifier.clone(),
                    key: m.key.clone(),
                    relation: relation.kind.clone(),
                    target: target.to_owned(),
                });
                continue;
            }
            match relation.kind.as_str() {
                "blocks" => {
                    depends_on
                        .entry(target.to_owned())
                        .or_default()
                        .insert((issue.number, issue.identifier.clone()));
                }
                "duplicate" if m.replaced_by.as_deref() == Some(target) => {}
                _ => {
                    mentions
                        .entry(issue.identifier.clone())
                        .or_default()
                        .insert((order(target), target.to_owned()));
                }
            }
        }
        for body in texts(issue) {
            for (prefix, number) in text::identifiers(body) {
                if !prefixes.contains(&prefix) {
                    continue;
                }
                let Some(target) = by_number.get(&number) else {
                    continue;
                };
                if *target != issue.identifier {
                    mentions
                        .entry(issue.identifier.clone())
                        .or_default()
                        .insert((number, (*target).to_owned()));
                }
            }
        }
    }

    let github = base.origin.as_deref().and_then(closed_items::github);
    let mut tickets = Vec::new();
    let mut links = Vec::new();
    let mut works = Vec::new();
    let mut notes = Vec::new();
    let mut counts = ImportCounts::default();
    let mut planned = Vec::with_capacity(mapped.len());
    for m in &mapped {
        let issue = m.issue;
        let empty = HeldTicket::default();
        let had = m.held.unwrap_or(&empty);
        match m.held {
            Some(h) => {
                counts.present += 1;
                let fields = diverged(m, h);
                if !fields.is_empty() {
                    entries.push(ImportEntry::Diverged {
                        ticket: issue.identifier.clone(),
                        key: m.key.clone(),
                        fields,
                    });
                }
            }
            None => {
                tickets.push(ticket(m));
                count(&mut counts, m);
            }
        }

        let link = LinkChange {
            identifier: issue.identifier.clone(),
            parent: m.parent.clone().filter(|_| had.parent.is_none()),
            depends_on: missing(depends_on.get(&issue.identifier), &had.depends_on),
            mentions: missing(mentions.get(&issue.identifier), &had.mentions),
            replaced_by: m.replaced_by.clone().filter(|_| had.replaced_by.is_none()),
        };
        counts.parent += usize::from(link.parent.is_some());
        counts.replaced_by += usize::from(link.replaced_by.is_some());
        counts.depends_on += link.depends_on.len();
        counts.mentions += link.mentions.len();
        if link
            != (LinkChange {
                identifier: issue.identifier.clone(),
                ..LinkChange::default()
            })
        {
            links.push(link);
        }

        if m.resolution == Some("done") {
            let found = work(issue, base, github.as_deref(), &prefixes);
            if found.iter().all(|w| w.kind == WorkKind::Artifact) {
                entries.push(ImportEntry::DoneWithoutCommit {
                    ticket: issue.identifier.clone(),
                    key: m.key.clone(),
                });
            } else if !named(base, &issue.identifier) {
                let old = prefixes[1..]
                    .iter()
                    .map(|p| format!("{p}-{}", issue.number))
                    .find(|id| named(base, id));
                if let Some(old) = old {
                    entries.push(ImportEntry::NamedOnlyByOldKey {
                        ticket: issue.identifier.clone(),
                        key: m.key.clone(),
                        old,
                    });
                }
            }
            for w in found {
                if had.work.contains(&w.held_as()) {
                    continue;
                }
                *counts
                    .work
                    .entry(kind_name(&w.kind).to_owned())
                    .or_default() += 1;
                works.push(w);
            }
        }

        let mut comments: Vec<_> = issue.comments.iter().collect();
        comments.sort_by(|a, b| (&a.created_at, &a.id).cmp(&(&b.created_at, &b.id)));
        for c in comments {
            let pair = (c.created_at.clone(), c.body.clone());
            if had.notes.contains(&pair) {
                continue;
            }
            let reply_to = c.parent.as_deref().and_then(|p| {
                issue
                    .comments
                    .iter()
                    .find(|o| o.id == p)
                    .map(|o| (o.created_at.clone(), o.body.clone()))
            });
            notes.push(NewNote {
                identifier: issue.identifier.clone(),
                body: c.body.clone(),
                created_at: c.created_at.clone(),
                by: author(c.author.as_deref()),
                reply_to,
            });
            counts.notes += 1;
        }

        report_ticket(m, &mut entries);
        planned.push(PlannedTicket {
            identifier: issue.identifier.clone(),
            key: m.key.clone(),
            title: issue.title.clone(),
            kind: m.kind.to_owned(),
            status: m.status.to_owned(),
            resolution: m.resolution.map(str::to_owned),
            priority: m.priority,
            labels: m.labels.clone(),
            parent: m.parent.clone(),
            present: m.held.is_some(),
        });
    }
    counts.create = tickets.len();

    let report = ImportReport {
        state: ImportState::Checked,
        snapshot: SnapshotInfo {
            workspace: snapshot.workspace.clone(),
            team: snapshot.team.key.clone(),
            exported_at: snapshot.exported_at.clone(),
            issues: issues.len(),
        },
        tag: tag.to_owned(),
        counts,
        tickets: planned,
        reports: entries,
        not_carried: not_carried(&issues, &prefixes),
    };
    Ok(Plan {
        tickets,
        links,
        works,
        notes,
        report,
    })
}

/// What `issue` becomes, or the refusal its key or an earlier import gives.
fn map<'a>(
    issue: &'a Issue,
    tag: &str,
    held: &'a Held,
    parents: &BTreeSet<&str>,
    by_identifier: &BTreeMap<&str, &Issue>,
    entries: &mut Vec<ImportEntry>,
) -> Result<Mapped<'a>, PlanError> {
    let key = format!("{tag}.{}", issue.number);
    let held_ticket = held.tickets.get(&issue.identifier);
    match held_ticket {
        Some(h) if h.key.split('.').next() != Some(tag) => {
            return Err(PlanError::TagDiffers {
                identifier: issue.identifier.clone(),
                key: h.key.clone(),
            })
        }
        Some(_) => {}
        None => {
            if let Some(holder) = held.keys.get(&key) {
                if holder.as_deref() != Some(issue.identifier.as_str()) {
                    return Err(PlanError::KeyTaken {
                        key,
                        holder: holder.clone(),
                    });
                }
            }
        }
    }
    let key = held_ticket.map_or(key, |h| h.key.clone());
    let epic = parents.contains(issue.identifier.as_str());
    let has = |label: &str| issue.labels.iter().any(|l| l.eq_ignore_ascii_case(label));
    let kind = if epic {
        "epic"
    } else if has("needs-owner") {
        "question"
    } else if has("rfc") {
        "decision"
    } else if has("bug") {
        "bug"
    } else if has("feature") {
        "feature"
    } else {
        "chore"
    };
    let duplicate_of = issue
        .relations
        .iter()
        .find(|r| r.kind == "duplicate" && by_identifier.contains_key(r.related.as_str()))
        .map(|r| r.related.clone());
    let (status, resolution, replaced_by) = match issue.state.kind.as_str() {
        "started" => ("in_progress", None, None),
        "completed" => ("closed", Some("done"), None),
        "canceled" => ("closed", Some("canceled"), None),
        "duplicate" => match duplicate_of {
            Some(target) => ("closed", Some("replaced"), Some(target)),
            None => {
                entries.push(ImportEntry::DuplicateWithoutTarget {
                    ticket: issue.identifier.clone(),
                    key: key.clone(),
                });
                ("closed", Some("canceled"), None)
            }
        },
        _ => ("open", None, None),
    };
    let priority = match issue.priority {
        1..=4 => Some(i64::from(issue.priority) - 1),
        _ => None,
    };
    let mut labels = issue.labels.clone();
    if let Some(project) = &issue.project {
        let label = slug(project);
        if !labels.contains(&label) {
            labels.push(label);
        }
    }
    let parent = match issue.parent.as_deref() {
        None => None,
        Some(p) if !by_identifier.contains_key(p) => {
            entries.push(ImportEntry::OutsideSnapshot {
                ticket: issue.identifier.clone(),
                key: key.clone(),
                relation: "parent".to_owned(),
                target: p.to_owned(),
            });
            None
        }
        Some(p) if epic => {
            entries.push(ImportEntry::ParentDropped {
                ticket: issue.identifier.clone(),
                key: key.clone(),
                parent: p.to_owned(),
            });
            None
        }
        Some(p) => Some(p.to_owned()),
    };
    Ok(Mapped {
        issue,
        key,
        kind,
        status,
        resolution,
        priority,
        labels,
        parent,
        replaced_by,
        held: held_ticket,
    })
}

/// The ticket `m` creates.
fn ticket(m: &Mapped<'_>) -> NewTicket {
    let issue = m.issue;
    let mut fields: Vec<(&'static str, Field)> = vec![
        ("type", Field::Text(m.kind.to_owned())),
        ("title", Field::Text(issue.title.clone())),
        ("status", Field::Text(m.status.to_owned())),
    ];
    if let Some(description) = issue.description.as_deref().filter(|d| !d.is_empty()) {
        fields.push(("description", Field::Text(description.to_owned())));
    }
    if let Some(resolution) = m.resolution {
        fields.push(("resolution", Field::Text(resolution.to_owned())));
        let at = match resolution {
            "done" => issue.completed_at.as_ref(),
            _ => issue.canceled_at.as_ref(),
        }
        .unwrap_or(&issue.updated_at);
        fields.push(("closedAt", Field::Text(at.clone())));
        let comment = match (resolution, &m.replaced_by) {
            ("done", _) => "Done in Linear.".to_owned(),
            ("replaced", Some(target)) => format!("A duplicate of {target} in Linear."),
            _ => "Canceled in Linear.".to_owned(),
        };
        fields.push(("closingComment", Field::Text(comment)));
    }
    if let Some(priority) = m.priority {
        fields.push(("priority", Field::Int(priority)));
    }
    if let Some(due) = &issue.due_date {
        fields.push(("due", Field::Text(due.clone())));
    }
    if let Some(assignee) = &issue.assignee {
        fields.push(("assignee", Field::Text(assignee.clone())));
    }
    NewTicket {
        identifier: issue.identifier.clone(),
        key: m.key.clone(),
        fields,
        labels: m.labels.clone(),
        created_at: issue.created_at.clone(),
        updated_at: issue.updated_at.clone(),
        by: author(issue.creator.as_deref()),
        first_note: format!(
            "Imported from Linear as `{}` ({}).",
            issue.identifier, issue.url
        ),
    }
}

/// The fields of the held ticket `h` that differ from what Linear says now, in name order.
fn diverged(m: &Mapped<'_>, h: &HeldTicket) -> Vec<String> {
    let now: BTreeMap<&str, Option<String>> = [
        ("type", Some(m.kind.to_owned())),
        ("title", Some(m.issue.title.clone())),
        ("status", Some(m.status.to_owned())),
        ("resolution", m.resolution.map(str::to_owned)),
        ("priority", m.priority.map(|p| p.to_string())),
    ]
    .into();
    now.into_iter()
        .filter(|(name, value)| h.fields.get(*name) != value.as_ref())
        .map(|(name, _)| name.to_owned())
        .collect()
}

/// The identifiers of `wanted` the ticket does not hold yet, in Linear number order.
fn missing(wanted: Option<&BTreeSet<(u64, String)>>, held: &BTreeSet<String>) -> Vec<String> {
    wanted
        .into_iter()
        .flatten()
        .filter(|(_, id)| !held.contains(id))
        .map(|(_, id)| id.clone())
        .collect()
}

/// The work links of the done issue `issue`: one for each commit of `base` that names its
/// identifier, or the identifier under one of the team's earlier keys, oldest first; the Linear
/// issue as an artifact when none does.
fn work(issue: &Issue, base: &Base, github: Option<&str>, prefixes: &[&str]) -> Vec<NewWork> {
    let position: BTreeMap<&str, usize> = base
        .commits
        .iter()
        .enumerate()
        .map(|(i, c)| (c.commit.as_str(), i))
        .collect();
    let mut found: BTreeMap<std::cmp::Reverse<usize>, NewWork> = BTreeMap::new();
    for prefix in prefixes {
        let id = format!("{prefix}-{}", issue.number);
        for moved in closed_items::work(base, github, &id) {
            let (kind, url, branch, commit) = match moved {
                MovedWork::Pr { url, commit } => (WorkKind::Pr, Some(url), None, commit),
                MovedWork::Branch { name, commit } => (WorkKind::Branch, None, Some(name), commit),
            };
            let at = position.get(commit.commit.as_str()).copied().unwrap_or(0);
            found.entry(std::cmp::Reverse(at)).or_insert(NewWork {
                identifier: issue.identifier.clone(),
                kind,
                url,
                branch,
                commit: Some(commit.commit.clone()),
                at: commit.at.clone(),
            });
        }
    }
    if found.is_empty() {
        return vec![NewWork {
            identifier: issue.identifier.clone(),
            kind: WorkKind::Artifact,
            url: Some(issue.url.clone()),
            branch: None,
            commit: None,
            at: issue
                .completed_at
                .clone()
                .unwrap_or_else(|| issue.updated_at.clone()),
        }];
    }
    found.into_values().collect()
}

/// Whether a commit of `base` names `id` in its title, as the on-main rule reads it.
fn named(base: &Base, id: &str) -> bool {
    base.commits
        .iter()
        .any(|c| closed::names_v1_id(&c.title, id))
}

/// What the report lists of `m` itself.
fn report_ticket(m: &Mapped<'_>, entries: &mut Vec<ImportEntry>) {
    let issue = m.issue;
    if issue.title.trim_start().starts_with("Owner:") {
        entries.push(ImportEntry::OwnerTitle {
            ticket: issue.identifier.clone(),
            key: m.key.clone(),
            kind: m.kind.to_owned(),
        });
    }
    if let Some(assignee) = &issue.assignee {
        entries.push(ImportEntry::AssigneeAsText {
            ticket: issue.identifier.clone(),
            key: m.key.clone(),
            assignee: assignee.clone(),
        });
    }
    if texts(issue).any(|t| text::uploads(t) > 0) {
        entries.push(ImportEntry::Upload {
            ticket: issue.identifier.clone(),
            key: m.key.clone(),
        });
    }
}

/// Counts the ticket `m` creates.
fn count(counts: &mut ImportCounts, m: &Mapped<'_>) {
    *counts.types.entry(m.kind.to_owned()).or_default() += 1;
    let status = match m.resolution {
        Some(r) => format!("{}/{r}", m.status),
        None => m.status.to_owned(),
    };
    *counts.statuses.entry(status).or_default() += 1;
    *counts
        .linear_states
        .entry(m.issue.state.name.clone())
        .or_default() += 1;
    let priority = m.priority.map_or("unset".to_owned(), |p| format!("P{p}"));
    *counts.priorities.entry(priority).or_default() += 1;
    for label in &m.labels {
        *counts.labels.entry(label.clone()).or_default() += 1;
    }
}

/// What the snapshot holds that the import cannot carry.
fn not_carried(issues: &[&Issue], prefixes: &[&str]) -> Vec<NotCarried> {
    let comments: usize = issues.iter().map(|i| i.comments.len()).sum();
    let merged = issues
        .iter()
        .filter(|i| matches!(i.state.kind.as_str(), "backlog" | "unstarted" | "triage"))
        .count();
    let projects = issues.iter().filter(|i| i.project.is_some()).count();
    let all_texts = || issues.iter().flat_map(|i| texts(i));
    let urls: usize = all_texts().map(text::linear_urls).sum();
    let uploads: usize = all_texts().map(text::uploads).sum();
    let others = all_texts()
        .flat_map(text::identifiers)
        .filter(|(prefix, _)| !prefixes.contains(prefix) && text::may_be_team(prefix))
        .count();
    let items = [
        (
            "authors",
            issues.len() + comments,
            "every ticket and note names its Linear author as `linear:<name>`; where agents used the owner's key, Linear names the owner",
        ),
        (
            "backlog_and_todo",
            merged,
            "Backlog, Todo and Triage all become `open`; which of them a ticket was is not kept",
        ),
        (
            "history",
            issues.len(),
            "Linear's state history, comment edits, reactions and subscribers are not read",
        ),
        (
            "projects",
            projects,
            "a project becomes a label of the same name in lower case, such as `migrate-to-nocentraldb`",
        ),
        (
            "linear_urls",
            urls,
            "links into Linear stay in the text as written and keep pointing at Linear",
        ),
        (
            "other_identifiers",
            others,
            "identifiers of other teams' issues, such as `NOC-12`, stay in the text and link nothing",
        ),
        (
            "uploads",
            uploads,
            "files uploaded to Linear stay as links, which are signed and expire",
        ),
    ];
    items
        .into_iter()
        .filter(|(_, count, _)| *count > 0)
        .map(|(what, count, detail)| NotCarried {
            what: what.to_owned(),
            count,
            detail: detail.to_owned(),
        })
        .collect()
}

/// The texts of an issue: its description and its comments.
fn texts<'a>(issue: &'a Issue) -> impl Iterator<Item = &'a str> + 'a {
    issue
        .description
        .as_deref()
        .into_iter()
        .chain(issue.comments.iter().map(|c| c.body.as_str()))
}

fn author(name: Option<&str>) -> String {
    format!("{AUTHOR}{}", name.unwrap_or(UNKNOWN))
}

fn kind_name(kind: &WorkKind) -> &'static str {
    match kind {
        WorkKind::Pr => "pr",
        WorkKind::Branch => "branch",
        WorkKind::Artifact => "artifact",
    }
}

/// A project's name as a label: lower case, with a hyphen for every run of other characters.
fn slug(name: &str) -> String {
    let mut out = String::new();
    for c in name.chars() {
        if c.is_alphanumeric() {
            out.extend(c.to_lowercase());
        } else if !out.ends_with('-') && !out.is_empty() {
            out.push('-');
        }
    }
    out.trim_end_matches('-').to_owned()
}

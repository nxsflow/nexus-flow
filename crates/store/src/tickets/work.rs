//! Linking work to a ticket (RFC 0002, "Work links"): `work` adds a PR, a branch or an artifact
//! to a ticket, or updates the ticket's link with the same URL (a PR, an artifact) or branch name
//! (a branch linked alone), and writes only the fields the writer gives. A new PR is recorded
//! `open` until a state is given. Whenever it sets a PR's state, it writes `stateAt`, the instant
//! it set it (NEX-255). Recording a PR `closed` on a ticket closed as done reopens it in
//! the same change, with a note that names the PR, when none of its other work links still holds
//! it: an open or merged PR, a branch or an artifact.

use nocentraldb::{Object, ObjectId, Value};

use super::create::{me, repository};
use super::keys::{self, TICKETS};
use super::lifecycle::reopening;
use super::notes::NOTES;
use super::show::read;
use super::time;
use super::{NewWork, Ticket, TicketError, WorkLink};
use crate::id::SpaceId;
use crate::opened::Opened;

/// The work links.
pub(super) const WORK: &str = "ticketsWork";

/// The index of the work links and the notes by their ticket.
const BY_TICKET: &str = "byTicket";

/// The kinds of work link, in the order `show` lists them within one instant.
const KINDS: [&str; 3] = ["pr", "branch", "artifact"];

/// Adds `work` to the ticket of the repository space of `opened` that `key` names, by key or
/// object id, or updates its link with the same URL or branch, as one change; returns the ticket
/// as [`show`](super::show) reads it.
pub async fn work(opened: &Opened, key: &str, work: NewWork) -> Result<Ticket, TicketError> {
    let work = check(work)?;
    let (space_id, space) = repository(opened)?;
    if opened.check_write(&space_id, WORK).is_err() {
        return Err(TicketError::NotATicketSpace { space: space_id });
    }
    let id = keys::resolve(opened, &space_id, key).await?;
    let ticket =
        opened
            .get(&space_id, TICKETS, id)
            .await?
            .ok_or_else(|| TicketError::Database {
                message: format!("the ticket {id} is not in the local copy"),
            })?;
    let links = stored(opened, &space_id, id).await?;
    let existing = links.iter().find(|l| work.matches(l));
    let state = match (&work.state, existing) {
        (Some(state), _) => Some(state.clone()),
        (None, Some(link)) => text(link, "state")?,
        (None, None) => (work.kind == "pr").then(|| "open".to_owned()),
    };
    let mut held = false;
    for other in links
        .iter()
        .filter(|l| Some(l.id()) != existing.map(Object::id))
    {
        held |= holds(other)?;
    }
    let done = text(&ticket, "status")?.as_deref() == Some("closed")
        && text(&ticket, "resolution")?.as_deref() == Some("done");
    let reopen = work.state.as_deref() == Some("closed") && done && !held;
    let me = me(space).await?.to_string();
    let (now, noted) = time::now_and_micros();
    let mut values: Vec<(&str, Value)> = Vec::new();
    for (field, value) in [
        ("branch", &work.branch),
        ("commit", &work.commit),
        ("state", &work.state),
    ] {
        if let Some(value) = value {
            values.push((field, Value::from(value.as_str())));
        }
    }
    if work.state.is_some() {
        values.push(("stateAt", Value::from(now.as_str())));
    }
    if existing.is_some() && values.is_empty() && !reopen {
        return read(opened, &space_id, id).await;
    }
    opened
        .write(&space_id, |w| {
            match existing {
                Some(link) => w.update(WORK, link.id(), values.clone())?,
                None => {
                    let mut values = values.clone();
                    values.extend([
                        ("ticket", Value::from(id)),
                        ("kind", Value::from(work.kind)),
                        ("createdAt", Value::from(now.as_str())),
                        ("createdBy", Value::from(me.as_str())),
                    ]);
                    if let Some(url) = &work.url {
                        values.push(("url", Value::from(url.as_str())));
                    }
                    if work.state.is_none() {
                        if let Some(state) = &state {
                            values.push(("state", Value::from(state.as_str())));
                            values.push(("stateAt", Value::from(now.as_str())));
                        }
                    }
                    w.create(WORK, values)?;
                }
            }
            if reopen {
                w.update(TICKETS, id, reopening(&now, &me))?;
                let url = work.url.as_deref().unwrap_or_default();
                let body = format!(
                    "Reopened: the PR {url} was closed without merge, and no other work holds the ticket."
                );
                w.create(
                    NOTES,
                    [
                        ("ticket", Value::from(id)),
                        ("body", Value::from(body.as_str())),
                        ("createdAt", Value::from(noted.as_str())),
                        ("createdBy", Value::from(me.as_str())),
                    ],
                )?;
            }
            Ok(())
        })
        .await?;
    read(opened, &space_id, id).await
}

/// The work links of the ticket `id`, as `show` lists them: in the order they were linked, then
/// by kind (PR, branch, artifact), then by URL or branch name; beside each, its `stateAt`, which
/// `show` does not print and the flag `pr_closed_unmerged` reads.
pub(super) async fn links(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<(Vec<WorkLink>, Vec<Option<String>>), TicketError> {
    let mut links = Vec::new();
    for object in stored(opened, space, id).await? {
        let link = WorkLink {
            kind: text(&object, "kind")?.unwrap_or_default(),
            url: text(&object, "url")?,
            branch: text(&object, "branch")?,
            state: text(&object, "state")?,
            commit: text(&object, "commit")?,
            on_main: None,
            created_at: text(&object, "createdAt")?,
        };
        links.push((link, text(&object, "stateAt")?));
    }
    let rank = |kind: &str| KINDS.iter().position(|k| *k == kind);
    links.sort_by(|(a, _), (b, _)| {
        (&a.created_at, rank(&a.kind), &a.url, &a.branch).cmp(&(
            &b.created_at,
            rank(&b.kind),
            &b.url,
            &b.branch,
        ))
    });
    Ok(links.into_iter().unzip())
}

async fn stored(
    opened: &Opened,
    space: &SpaceId,
    id: ObjectId,
) -> Result<Vec<Object>, TicketError> {
    Ok(opened
        .find(space, WORK, BY_TICKET, vec![Value::from(id)])
        .await?)
}

/// Whether the work link `object` still holds a done ticket: an open or merged PR, a branch or
/// an artifact.
fn holds(object: &Object) -> Result<bool, TicketError> {
    Ok(match text(object, "kind")?.as_deref() {
        Some("pr") => matches!(text(object, "state")?.as_deref(), Some("open" | "merged")),
        _ => true,
    })
}

/// A work link after its checks: its kind, and the URL that identifies a PR or an artifact.
struct Checked {
    kind: &'static str,
    url: Option<String>,
    branch: Option<String>,
    state: Option<String>,
    commit: Option<String>,
}

impl Checked {
    /// Whether `object` is the ticket's link this one updates: of the same kind, with the same
    /// URL, or for a branch linked alone the same branch name.
    fn matches(&self, object: &Object) -> bool {
        let field = |name| object.get::<&str>(name).ok().flatten();
        field("kind") == Some(self.kind)
            && match self.kind {
                "branch" => field("branch") == self.branch.as_deref(),
                _ => field("url") == self.url.as_deref(),
            }
    }
}

/// The checks that need no database: one piece of work, and only the fields of its kind.
fn check(work: NewWork) -> Result<Checked, TicketError> {
    let kind = match (&work.pr, &work.branch, &work.artifact) {
        (Some(_), _, None) => "pr",
        (None, Some(_), None) => "branch",
        (None, _, Some(_)) if work.pr.is_none() => "artifact",
        _ => return Err(TicketError::NoWork),
    };
    if kind == "artifact" && work.branch.is_some() {
        return Err(TicketError::NotForWork {
            field: "branch",
            kind,
        });
    }
    if kind != "pr" {
        for (field, value) in [("state", &work.state), ("commit", &work.commit)] {
            if value.is_some() {
                return Err(TicketError::NotForWork { field, kind });
            }
        }
    }
    for (field, value) in [
        ("pr", &work.pr),
        ("branch", &work.branch),
        ("artifact", &work.artifact),
    ] {
        if let Some(text) = value.as_deref().filter(|t| !is_one_line(t)) {
            return Err(TicketError::NotOneLine {
                field,
                text: text.to_owned(),
            });
        }
    }
    if let Some(text) = work
        .state
        .as_deref()
        .filter(|s| !["open", "merged", "closed"].contains(s))
    {
        return Err(TicketError::NotAWorkState {
            text: text.to_owned(),
        });
    }
    if let Some(text) = work.commit.as_deref().filter(|c| !is_commit(c)) {
        return Err(TicketError::NotACommit {
            text: text.to_owned(),
        });
    }
    Ok(Checked {
        kind,
        url: work.pr.or(work.artifact),
        branch: work.branch,
        state: work.state,
        commit: work.commit,
    })
}

fn is_one_line(text: &str) -> bool {
    !text.trim().is_empty() && !text.contains(['\n', '\r'])
}

/// 4 to 64 hex digits: an abbreviated or full SHA-1 or SHA-256 commit id.
fn is_commit(text: &str) -> bool {
    (4..=64).contains(&text.len()) && text.bytes().all(|b| b.is_ascii_hexdigit())
}

fn text(object: &Object, field: &str) -> Result<Option<String>, TicketError> {
    Ok(object.get::<&str>(field)?.map(str::to_owned))
}

//! The move's closed tickets (RFC 0008, "How the ops are replayed", "Closed items and their
//! work"): v1 records no work for an item and no resolution for a close, so after the replay the
//! move resolves each closed ticket it wrote from the commits of the base branch that name its v1
//! id. This module reads those commits ([`base`]), lists the closed tickets still without a
//! resolution ([`unresolved`]), and writes one ticket's resolution and work links as one change
//! of the move ([`resolve`]). Which commit gives which link is the migrate crate's rule.
//!
//! The change sets only `resolution` and creates the links: the closing comment, `closedAt`,
//! `updatedAt` and `updatedBy` stay as the ticket's last v1 op wrote them. A link carries the
//! commit and, as its `createdAt`, the commit's committer date; its `createdBy` is the member the
//! move writes as. A deleted ticket is left as it is.

use nocentraldb::{ObjectId, Space, Value};

use super::replay::{MovedTickets, ReplayError};
use crate::derived::titles;
use crate::git::Git;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;

/// The work links.
const WORK: &str = "ticketsWork";
/// A ticket's work links.
const BY_TICKET: &str = "byTicket";

/// A commit reachable from the base branch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BaseCommit {
    /// Its full object id.
    pub commit: String,
    /// Its committer date, RFC 3339.
    pub at: String,
    pub title: String,
}

/// The checkout's base branch, as the move reads it from the local git.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Base {
    /// The base branch's name, `[git] base`.
    pub branch: String,
    /// The URL of the remote `origin`, when there is one.
    pub origin: Option<String>,
    /// Every commit reachable from the base branch, newest first.
    pub commits: Vec<BaseCommit>,
}

/// The base branch of the checkout of `opened`; `None` without a checkout, or when git cannot
/// read it.
pub fn base(opened: &Opened) -> Option<Base> {
    let checkout = opened.checkout()?;
    let git = Git::open(&checkout.path, &checkout.base)?;
    let commits = git
        .commits()?
        .into_iter()
        .map(|(commit, at, title)| BaseCommit { commit, at, title })
        .collect();
    Some(Base {
        branch: checkout.base.clone(),
        origin: git.remote_url("origin"),
        commits,
    })
}

/// Whether `title` names the v1 id `v1_id` as a token standing alone, as the on-main rule reads it.
pub fn names_v1_id(title: &str, v1_id: &str) -> bool {
    titles::names_token(title, v1_id)
}

/// A work link the move records for a closed ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MovedWork {
    /// A merged pull request at `url`, merged as `commit`.
    Pr { url: String, commit: BaseCommit },
    /// The branch `name`, which holds `commit`.
    Branch { name: String, commit: BaseCommit },
}

/// How a closed ticket is resolved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Resolution {
    /// Done, with the work that did it.
    Done(Vec<MovedWork>),
    Canceled,
}

/// The v1 ids of the tickets of `moved` that are closed and have no resolution yet, deleted ones
/// left out, in bytewise order.
pub async fn unresolved(opened: &Opened, moved: &MovedTickets) -> Result<Vec<String>, ReplayError> {
    let (space, _) = repository(opened)?;
    let mut ids = Vec::new();
    for (v1_id, id) in &moved.ids {
        let Some(object) = opened.get(&space, TICKETS, *id).await? else {
            continue;
        };
        if object.deleted()
            || object.get::<&str>("status")? != Some("closed")
            || object.get::<&str>("resolution")?.is_some()
        {
            continue;
        }
        ids.push(v1_id.clone());
    }
    ids.sort();
    Ok(ids)
}

/// A moved ticket's resolution as the space holds it: what verifying compares with the rule.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HeldResolution {
    pub resolution: Option<String>,
    /// The commits of its work links, in bytewise order.
    pub commits: Vec<String>,
}

/// The resolution and work links of every ticket of `moved`, by v1 id, deleted tickets left out.
pub async fn resolutions(
    opened: &Opened,
    moved: &MovedTickets,
) -> Result<std::collections::BTreeMap<String, HeldResolution>, ReplayError> {
    let (space, _) = repository(opened)?;
    let mut held = std::collections::BTreeMap::new();
    for (v1_id, id) in &moved.ids {
        let Some(object) = opened.get(&space, TICKETS, *id).await? else {
            continue;
        };
        if object.deleted() {
            continue;
        }
        let mut commits = Vec::new();
        for link in opened
            .find(&space, WORK, BY_TICKET, vec![Value::from(*id)])
            .await?
        {
            if let Some(commit) = link.get::<&str>("commit")? {
                commits.push(commit.to_owned());
            }
        }
        commits.sort();
        held.insert(
            v1_id.clone(),
            HeldResolution {
                resolution: object.get::<&str>("resolution")?.map(str::to_owned),
                commits,
            },
        );
    }
    Ok(held)
}

/// Writes `resolution` to the ticket of the v1 item `v1_id`, which the run wrote, as one change
/// of the move: the resolution and, for `done`, each work link.
pub async fn resolve(
    opened: &Opened,
    moved: &MovedTickets,
    v1_id: &str,
    resolution: &Resolution,
) -> Result<(), ReplayError> {
    let (space, handle) = repository(opened)?;
    let id: ObjectId = *moved
        .ids
        .get(v1_id)
        .ok_or_else(|| ReplayError::UnknownItem {
            v1_id: v1_id.to_owned(),
        })?;
    let me = me(handle).await?;
    opened
        .write_as_move(&space, |w| {
            let (name, work) = match resolution {
                Resolution::Done(work) => ("done", work.as_slice()),
                Resolution::Canceled => ("canceled", &[][..]),
            };
            w.update(TICKETS, id, [("resolution", Value::from(name))])?;
            for link in work {
                w.create(WORK, link_values(id, link, &me))?;
            }
            Ok(())
        })
        .await?;
    Ok(())
}

/// The fields of the work link `link` of the ticket `id`, created by `me`.
fn link_values(id: ObjectId, link: &MovedWork, me: &str) -> Vec<(&'static str, Value)> {
    let commit = match link {
        MovedWork::Pr { commit, .. } | MovedWork::Branch { commit, .. } => commit,
    };
    let mut values = vec![
        ("ticket", Value::from(id)),
        ("commit", Value::from(commit.commit.as_str())),
        ("createdAt", Value::from(commit.at.as_str())),
        ("createdBy", Value::from(me)),
    ];
    match link {
        MovedWork::Pr { url, .. } => values.extend([
            ("kind", Value::from("pr")),
            ("url", Value::from(url.as_str())),
            ("state", Value::from("merged")),
            ("stateAt", Value::from(commit.at.as_str())),
        ]),
        MovedWork::Branch { name, .. } => values.extend([
            ("kind", Value::from("branch")),
            ("branch", Value::from(name.as_str())),
        ]),
    }
    values
}

/// The repository space and its handle: the first open space, which must be held.
fn repository(opened: &Opened) -> Result<(SpaceId, &Space), ReplayError> {
    match opened.spaces().first() {
        Some((id, Some(space))) => Ok((*id, space)),
        _ => Err(ReplayError::NoSpace),
    }
}

/// The member the database writes as in `space`.
async fn me(space: &Space) -> Result<String, ReplayError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id.to_string())
        .ok_or(ReplayError::NoSpace)
}

//! Every space of a browser database (NXS-551): a member a person's account follows into each
//! space its devices administer (NoCentralDB 0.6.0-beta.3), so one database in the browser holds
//! several spaces. [`all_caught_up`] syncs them in one wait, [`read_from`] makes the reads answer
//! from one of them, and [`listed`] names each with its kind and, for a repository space, the
//! name a coordination space the database holds gives it.

use std::time::Duration;

use nocentraldb::{Connection, Space, SpaceInfo, SpaceModel};

use crate::clock::{self, Instant};
use crate::id::SpaceId;
use crate::memory::{not_admitted, relay_failed, CaughtUpError};
use crate::open::InitError;
use crate::opened::Opened;
use crate::origin::{self, Origin};
use crate::requests::repositories;
use crate::space_kind::SpaceKind;
use crate::space_marker::{self, Marked};
use crate::sync::{connection, syncing, Behind, SpaceBehind, POLL};
use crate::unheld::{self, Unheld};

/// A space [`listed`] gives: its id, its kind, and its name.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed {
    pub space: SpaceId,
    /// The kind its marker names; `None` for a space without one, or whose markers disagree.
    pub kind: Option<SpaceKind>,
    /// For a repository space, the name the record of a coordination space the database holds
    /// gives it, from the first such space in the order of their ids; `None` for every other
    /// space, and for a repository space no held coordination space names.
    pub name: Option<String>,
    /// For a repository space, its repository's origin (RFC 0012, "The repository's origin in
    /// the space"); `None` for every other space, and for a repository space that holds none.
    pub origin: Option<Origin>,
}

/// Whether the SDK's entry `info` is a space a page reads: one of nexus-flow's model the member
/// is a member of, which leaves out the member's own account space.
fn read(info: &SpaceInfo) -> bool {
    info.model == Some(SpaceModel::Ours) && info.role.is_some()
}

/// The spaces `opened`'s database holds that a page reads, as [`crate::memory::spaces`] lists
/// them, each with its kind and name.
pub async fn listed(opened: &Opened) -> Result<Vec<Listed>, InitError> {
    let mut held: Vec<(SpaceId, Space, Option<SpaceKind>)> = Vec::new();
    for info in opened.db().spaces().list().await? {
        if !read(&info) {
            continue;
        }
        let space = opened.db().spaces().get(info.id).await?;
        let kind = match space_marker::read_held(opened, &space).await? {
            Marked::Kind(kind) => Some(kind),
            Marked::None | Marked::Conflict => None,
        };
        held.push((SpaceId(info.id), space, kind));
    }
    let mut names: Vec<(String, String)> = Vec::new();
    for (_, space, kind) in &held {
        if *kind == Some(SpaceKind::Coordination) {
            let records =
                repositories::in_held(opened, space)
                    .await
                    .map_err(|e| InitError::Database {
                        message: e.to_string(),
                    })?;
            names.extend(
                records
                    .into_iter()
                    .filter(|r| !r.left)
                    .map(|r| (r.space, r.name)),
            );
        }
    }
    let mut origins = Vec::with_capacity(held.len());
    for (_, space, kind) in &held {
        origins.push(match kind {
            Some(SpaceKind::Repository) => origin::read_held(opened, space).await?,
            _ => None,
        });
    }
    Ok(held
        .into_iter()
        .zip(origins)
        .map(|((space, _, kind), origin)| {
            let name = match kind {
                Some(SpaceKind::Repository) => {
                    let id = space.to_string();
                    names.iter().find(|(s, _)| *s == id).map(|(_, n)| n.clone())
                }
                _ => None,
            };
            Listed {
                space,
                kind,
                name,
                origin,
            }
        })
        .collect())
}

/// Makes the reads of `opened` answer from the space `space`, by id: the tickets, the members and
/// everything else a read takes from the repository space. A space the database does not hold
/// reads as not held.
pub async fn read_from(opened: &mut Opened, space: SpaceId) -> Result<(), InitError> {
    opened.open_by_id(space).await?;
    opened.read_first(&space);
    Ok(())
}

/// Syncs `opened` until every space it holds that a page reads is caught up with the relay: once
/// it is connected, so the relay told it every space of the member, no space is still being
/// joined, and none of them is behind. A space the member was removed from is no longer waited
/// for. A space still being joined is waited for without being opened, since it may be the
/// account space, of another model (NXS-621); it is opened once it is known to be of nexus-flow's
/// model. A connection that goes on without a space it is joining is connected again (NXS-598,
/// [`crate::unheld`]). With `timeout`, a wait that outlasts it fails with the spaces still behind.
pub async fn all_caught_up(
    opened: &mut Opened,
    timeout: Option<Duration>,
) -> Result<(), CaughtUpError> {
    opened.db().sync().resume().await;
    let deadline = timeout.map(|t| Instant::now() + t);
    let mut unheld = Unheld::default();
    loop {
        let sync = opened.db().sync().current();
        relay_failed(opened, &sync)?;
        let mut behind = Vec::new();
        for info in opened.db().spaces().list().await.map_err(InitError::from)? {
            let space = SpaceId(info.id);
            if info.model == Some(SpaceModel::Ours) {
                opened.open_by_id(space).await?;
            }
        }
        opened.refresh().await?;
        not_admitted(opened)?;
        for info in opened.db().spaces().list().await.map_err(InitError::from)? {
            let space = SpaceId(info.id);
            if info.joining {
                behind.push(SpaceBehind {
                    space,
                    held: false,
                    initial_sync_complete: false,
                    behind: 0,
                });
                continue;
            }
            if info.model != Some(SpaceModel::Ours) {
                continue;
            }
            let status = opened
                .spaces()
                .iter()
                .find(|(id, _)| *id == space)
                .and_then(|(_, held)| held.as_ref())
                .map(|held| held.status().current());
            let complete = status.as_ref().is_some_and(|s| s.initial_sync_complete);
            let removed = complete && info.role.is_none();
            let count = status.as_ref().map_or(0, |s| s.behind);
            if !removed && !(complete && count == 0) {
                behind.push(SpaceBehind {
                    space,
                    held: status.is_some(),
                    initial_sync_complete: complete,
                    behind: count,
                });
            }
        }
        let connected = sync.connection == Connection::Connected;
        if connected && behind.is_empty() {
            return Ok(());
        }
        let waiting = connected && syncing(&sync.error) && behind.iter().any(|s| !s.held);
        if unheld.reconnect(waiting) {
            unheld::reconnect(opened).await;
            continue;
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Err(CaughtUpError::TimedOut(Behind {
                connection: connection(sync.connection),
                error: sync.error,
                unconfirmed: sync.unconfirmed,
                spaces: behind,
            }));
        }
        clock::sleep(POLL).await;
    }
}

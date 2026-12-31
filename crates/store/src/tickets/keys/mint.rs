//! Minting a key (RFC 0002, "Ticket ids", "The number"): [`mint`] gives the key of the next ticket
//! the member the database runs as creates in a space: its own tag, and the highest number among
//! the keys with that tag in its copy, plus one; 1 when its copy holds none. NoCentralDB queries an
//! index only with its whole equality prefix fixed, so `byKey` cannot list the keys of one tag: the
//! keys are read through `byUpdatedAt`, which fixes nothing and so holds every ticket of the space.
//! [`mint_among`] mints the same way among other keys, such as the coordination space's goals and
//! requests (`crate::coordination_keys`).
//!
//! **A freed tag.** A tag passes on once its member is removed (NEX-73), and the guard on that
//! sits at minting (NEX-236): a member whose tag a removed member's record carries mints only
//! once its copy of the space has completed a sync since the database opened, which shows it
//! every key the tag's earlier holders created, or once its copy holds a key it created itself
//! with that tag (NEX-246). That first key came after a full sync, so the copy already holds the
//! earlier holders' keys, and keys are never deleted: from then on the member mints offline.

use nocentraldb::{MemberId, Space};

use super::{Key, KeyError, TICKETS};
use crate::id::SpaceId;
use crate::members::{self, record, tags::Tag};
use crate::opened::Opened;

/// The index that holds every ticket of a space.
const EVERY_TICKET: &str = "byUpdatedAt";

/// The key of the next ticket the database's member creates in the open space `space`. A freed
/// tag is refused until the copy has synced or holds a key the member created with it.
pub async fn mint(opened: &Opened, space: &SpaceId) -> Result<Key, KeyError> {
    mint_among(opened, space, every_key).await
}

/// The keys a ticket's key is minted among: every ticket's, goal's and factory proposal's of the
/// space, which share a tag's counter (RFC 0013, "Changing a rule", "Goals"; decided by pm on
/// NXS-637).
async fn every_key(opened: &Opened, space: &SpaceId) -> Result<Vec<Minted>, KeyError> {
    crate::factory::proposal::every_key(opened, space).await
}

/// The key of the next object the database's member creates in the open space `space`, among
/// the keys `every_key` reads there: [`mint`] reads the tickets', the coordination space the
/// goals' and requests'. A freed tag is refused until the copy has synced or holds a key the
/// member created with it.
pub(crate) async fn mint_among(
    opened: &Opened,
    space: &SpaceId,
    every_key: impl AsyncFnOnce(&Opened, &SpaceId) -> Result<Vec<Minted>, KeyError>,
) -> Result<Key, KeyError> {
    let synced = held(opened, space)?
        .status()
        .current()
        .initial_sync_complete;
    next_key(opened, space, synced, every_key).await
}

/// [`mint`], with whether the copy of `space` has completed a sync given.
#[cfg(test)]
pub(crate) async fn mint_synced(
    opened: &Opened,
    space: &SpaceId,
    synced: bool,
) -> Result<Key, KeyError> {
    next_key(opened, space, synced, every_key).await
}

/// A key in a copy of a space, with the member that created its object, if the object names one.
pub(crate) struct Minted {
    pub key: Key,
    pub created_by: Option<String>,
}

/// The member's tag and the highest number among `every_key`'s keys with it, plus one.
async fn next_key(
    opened: &Opened,
    space: &SpaceId,
    synced: bool,
    every_key: impl AsyncFnOnce(&Opened, &SpaceId) -> Result<Vec<Minted>, KeyError>,
) -> Result<Key, KeyError> {
    let held = held(opened, space)?;
    let me = me(held).await?;
    let tag = record::read(opened.db(), held, me)
        .await?
        .and_then(|r| r.tag)
        .and_then(|t| t.parse::<Tag>().ok())
        .ok_or(KeyError::NoTag { space: *space })?;
    let keys: Vec<Minted> = every_key(opened, space)
        .await?
        .into_iter()
        .filter(|minted| minted.key.tag == tag)
        .collect();
    let mine = me.to_string();
    let created_one = keys
        .iter()
        .any(|minted| minted.created_by.as_deref() == Some(mine.as_str()));
    if !synced && !created_one && freed(opened, held, me, tag).await? {
        return Err(KeyError::NotSynced {
            space: *space,
            tag: tag.to_string(),
        });
    }
    let highest = keys
        .iter()
        .map(|minted| minted.key.number)
        .max()
        .unwrap_or(0);
    Ok(Key {
        tag,
        number: highest + 1,
    })
}

/// What the database holds of the open space `space`.
fn held<'a>(opened: &'a Opened, space: &SpaceId) -> Result<&'a Space, KeyError> {
    match opened.spaces().iter().find(|(id, _)| id == space) {
        Some((_, Some(held))) => Ok(held),
        _ => Err(KeyError::NotHeld { space: *space }),
    }
}

/// The member the database runs as, in `space`.
async fn me(space: &Space) -> Result<MemberId, KeyError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id)
        .ok_or(KeyError::NotHeld {
            space: SpaceId(space.id()),
        })
}

/// Whether a record of a member other than `me` that is no longer a member of `space` carries
/// `tag`.
async fn freed(opened: &Opened, space: &Space, me: MemberId, tag: Tag) -> Result<bool, KeyError> {
    let me = me.to_string();
    let current: Vec<String> = members::ids(space)
        .await?
        .iter()
        .map(MemberId::to_string)
        .collect();
    Ok(record::tags(opened.db(), space)
        .await?
        .into_iter()
        .any(|(member, held)| held == Some(tag) && member != me && !current.contains(&member)))
}

/// The key of every ticket in the open space `space` that holds one, with its creator; a text
/// that is no key is left out.
pub(crate) async fn every_ticket_key(
    opened: &Opened,
    space: &SpaceId,
) -> Result<Vec<Minted>, KeyError> {
    let tickets = opened
        .find(space, TICKETS, EVERY_TICKET, Vec::new())
        .await?;
    let mut keys = Vec::new();
    for ticket in &tickets {
        if let Some(minted) = minted(ticket, "createdBy")? {
            keys.push(minted);
        }
    }
    Ok(keys)
}

/// The key of `object` and the member its field `creator` names, or `None` when its `key` is no
/// key. A ticket and a goal name their creator in `createdBy`, a request in `openedBy`.
pub(crate) fn minted(
    object: &nocentraldb::Object,
    creator: &str,
) -> Result<Option<Minted>, KeyError> {
    let Some(key) = object.get::<&str>("key")?.and_then(|k| k.parse().ok()) else {
        return Ok(None);
    };
    Ok(Some(Minted {
        key,
        created_by: object.get::<&str>(creator)?.map(str::to_owned),
    }))
}

//! Creating a space's factory space (RFC 0013, "The factory space", **Creating it.**): every
//! repository and coordination space gets one, on the device that creates it, right after the
//! space itself: `nxs init` and `nxs space create-coordination` call [`create`]. The device
//! creates the factory space, so it is its first admin, writes the records of its members
//! (`crate::members::factory`), then the `spaceFactory` record that names it in the space it
//! belongs to (`super::record`), with the SDK's own write.
//!
//! A space created before factory spaces existed gets one at the first `nxs sync` of a device of
//! the account that holds it as admin ([`ensure`]). Two such devices that sync for the first time
//! at once create one each; the record created first names the one that counts.

use std::fmt;

use nocentraldb::{MemberKind, Role, Space, Value};

use super::record::{self, COLLECTION};
use crate::clock;
use crate::genesis_text::utc;
use crate::id::SpaceId;
use crate::members::{self, OWNER};
use crate::opened::Opened;
use crate::space_kind::SpaceKind;
use crate::space_marker;

/// Creates the factory space of the open space `owner`, which this device just created or
/// administers, writes its members' records and the record in `owner` that names it, and returns
/// its id.
pub(crate) async fn create(opened: &Opened, owner: &SpaceId) -> Result<SpaceId, FactoryError> {
    let Some((_, Some(held))) = opened.spaces().iter().find(|(id, _)| id == owner) else {
        return Err(FactoryError(format!("the space {owner} is not held")));
    };
    let me = held
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .ok_or_else(|| FactoryError(format!("this device is not a member of {owner}")))?
        .id;
    let role = members::record::read(opened.db(), held, me)
        .await
        .map_err(|e| FactoryError(e.to_string()))?
        .and_then(|r| r.role)
        .unwrap_or_else(|| OWNER.to_owned());
    opened.writable().map_err(|e| FactoryError(e.to_string()))?;
    let factory = space_marker::create(opened.db(), SpaceKind::Factory).await?;
    members::factory::write_created(opened, &factory, &role)
        .await
        .map_err(|e| FactoryError(e.to_string()))?;
    let id = SpaceId(factory.id());
    write_record(held, &id, &me.to_string()).await?;
    Ok(id)
}

/// Gives each open repository or coordination space that names no factory space one, where this
/// database's member is a device and an admin of it (RFC 0013, **Creating it.**); returns how many
/// it created. pm, a role session and a device that only writes never create one.
pub async fn ensure(opened: &Opened) -> Result<usize, FactoryError> {
    let mut created = 0;
    for (id, space) in opened.spaces() {
        let Some(space) = space else { continue };
        if !matches!(
            opened.kind(id),
            Some(SpaceKind::Repository | SpaceKind::Coordination)
        ) {
            continue;
        }
        if record::read_held(opened, space).await?.is_some() {
            continue;
        }
        let admin = space
            .members()
            .list()
            .await?
            .into_iter()
            .any(|m| m.is_self && m.kind == MemberKind::Device && m.role == Some(Role::Admin));
        if !admin {
            continue;
        }
        create(opened, id).await?;
        created += 1;
    }
    Ok(created)
}

/// Writes the `spaceFactory` record naming `factory` into `space`, with `author` as its author.
async fn write_record(space: &Space, factory: &SpaceId, author: &str) -> Result<(), FactoryError> {
    let seconds = i64::try_from(clock::since_epoch().as_secs()).unwrap_or(i64::MAX);
    let now = utc(seconds).unwrap_or_default();
    space
        .write(|tx| {
            tx.create(
                COLLECTION,
                [
                    ("space", Value::from(factory.to_string().as_str())),
                    ("author", Value::from(author)),
                    ("createdAt", Value::from(now.as_str())),
                ],
            )
            .map(drop)
        })
        .await?;
    Ok(())
}

/// Why creating a factory space failed: the database could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryError(pub String);

impl From<nocentraldb::Error> for FactoryError {
    fn from(e: nocentraldb::Error) -> Self {
        FactoryError(e.to_string())
    }
}

impl fmt::Display for FactoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the factory space could not be created: {}", self.0)
    }
}

impl std::error::Error for FactoryError {}

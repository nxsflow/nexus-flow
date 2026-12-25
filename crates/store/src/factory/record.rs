//! How a repository or coordination space finds its factory space (RFC 0013, "The factory space",
//! **Finding it.**): one `spaceFactory` record in the space it belongs to, written once, by the
//! device that creates the factory space. It is read as `spaceOrigin` is (`crate::origin`): the
//! object created first wins, ties broken by the smaller object id, and a record whose `space` is
//! no space id reads as none. Only the store writes it, with the SDK's own write: [`check`]
//! refuses every write of it through `Opened::write`, so a reader without a checkout, such as
//! manufakt.io, finds the space's rules from the space alone, and no caller points it elsewhere.

use std::fmt;

use nocentraldb::{Object, Space};

use crate::id::SpaceId;
use crate::opened::Opened;

/// The frame's collection that names a space's factory space.
pub const COLLECTION: &str = "spaceFactory";

/// The index that finds a space's records.
const BY_CREATED_AT: &str = "byCreatedAt";

/// The factory space of the first open space, from the local copy; `None` when the space holds no
/// record, or the database holds none of the space yet.
pub async fn read(opened: &Opened) -> Result<Option<SpaceId>, nocentraldb::Error> {
    let Some((id, Some(_))) = opened.spaces().first() else {
        return Ok(None);
    };
    Ok(first(
        &opened
            .find(id, COLLECTION, BY_CREATED_AT, Vec::new())
            .await?,
    ))
}

/// The factory space of the held space `space`, whether or not it is open.
pub async fn read_held(
    opened: &Opened,
    space: &Space,
) -> Result<Option<SpaceId>, nocentraldb::Error> {
    Ok(first(
        &opened
            .find_in(space, COLLECTION, BY_CREATED_AT, Vec::new())
            .await?,
    ))
}

/// The factory space `space` names, read straight from `db`, as a check of a database that opens
/// no engine reads it (`crate::space_move`).
pub(crate) async fn read_in(
    db: &nocentraldb::Db,
    space: &Space,
) -> Result<Option<SpaceId>, nocentraldb::Error> {
    let query = db.index(COLLECTION, BY_CREATED_AT)?.take(PAGE);
    Ok(first(&space.find(query).await?.items))
}

/// The space `space` and the factory space it names, if any, in the order of their ids: what
/// `nxs init` leaves in a database of its own, which a check that only it wrote compares the
/// database's spaces with (`crate::space_move`, `crate::space_merge`).
pub(crate) async fn with_factory(
    db: &nocentraldb::Db,
    space: &Space,
) -> Result<Vec<SpaceId>, nocentraldb::Error> {
    let mut spaces: Vec<SpaceId> = std::iter::once(SpaceId(space.id()))
        .chain(read_in(db, space).await?)
        .collect();
    spaces.sort();
    Ok(spaces)
}

/// The most records a read takes, NoCentralDB's largest page: a space holds one record, and a
/// few more only when two admin devices raced to create its factory space.
const PAGE: usize = 1000;

/// The factory space among `objects`: the one created first, ties broken by the smaller object id.
fn first(objects: &[Object]) -> Option<SpaceId> {
    objects
        .iter()
        .filter(|o| !o.deleted())
        .min_by_key(|o| (field(o, "createdAt"), o.id().to_string()))
        .and_then(|o| field(o, "space").parse().ok())
}

/// The field `name` of `object`, empty when it holds no string.
fn field(object: &Object, name: &str) -> String {
    object
        .get::<&str>(name)
        .ok()
        .flatten()
        .unwrap_or_default()
        .to_owned()
}

/// Whether a write of `collection` may go through the store's write path: every collection but
/// the record of the space's factory space, which only the store writes.
pub fn check(collection: &str) -> Result<(), FactoryRecordWrite> {
    if collection == COLLECTION {
        Err(FactoryRecordWrite)
    } else {
        Ok(())
    }
}

/// Why a write was refused: its collection is the record of the space's factory space, which only
/// the device that creates the factory space writes.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FactoryRecordWrite;

impl fmt::Display for FactoryRecordWrite {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{COLLECTION} is written only by the device that creates the factory space, so this write is refused"
        )
    }
}

impl std::error::Error for FactoryRecordWrite {}

//! How a repository or coordination space finds its factory space (RFC 0013, "The factory space",
//! **Finding it.**): one `spaceFactory` record in the space it belongs to.

use std::fmt;

use crate::id::SpaceId;
use crate::opened::Opened;

/// The frame's collection that names a space's factory space.
pub const COLLECTION: &str = "spaceFactory";

/// The factory space of the first open space, from the local copy.
pub async fn read(_opened: &Opened) -> Result<Option<SpaceId>, nocentraldb::Error> {
    Ok(None)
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

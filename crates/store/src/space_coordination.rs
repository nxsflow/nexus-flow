//! The repository's side of its join to a coordination (RFC 0013, "The coordination join lives in
//! the spaces").

use crate::id::SpaceId;
use crate::opened::Opened;

/// The collection, in the repository space.
pub const COLLECTION: &str = "spaceCoordination";

/// The coordination of the repository space, the first open space, from the local copy.
pub async fn read(_opened: &Opened) -> Result<Option<SpaceId>, nocentraldb::Error> {
    Ok(None)
}

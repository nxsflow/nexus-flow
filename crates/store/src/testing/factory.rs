//! A space's factory record, written as the device that creates the factory space writes it
//! (RFC 0013, "The factory space", **Finding it.**), with the SDK's own write: the tests of the
//! reading and of the write path's refusal need one, with a `createdAt` of their choosing.

use nocentraldb::{ObjectId, Value};

use crate::factory::record::COLLECTION;
use crate::id::SpaceId;
use crate::opened::Opened;

/// Writes a `spaceFactory` object naming `factory` into the open space `space`, created at
/// `created_at`, and returns its id.
pub async fn write_record(
    opened: &Opened,
    space: &SpaceId,
    factory: &str,
    created_at: &str,
) -> ObjectId {
    let held = opened
        .spaces()
        .iter()
        .find(|(id, _)| id == space)
        .and_then(|(_, held)| held.as_ref())
        .expect("the space is open and held");
    let mut id = None;
    held.write(|tx| {
        id = Some(tx.create(
            COLLECTION,
            [
                ("space", Value::from(factory)),
                ("author", Value::from("a member")),
                ("createdAt", Value::from(created_at)),
            ],
        )?);
        Ok(())
    })
    .await
    .expect("the record is written");
    id.expect("the create returned its id")
}

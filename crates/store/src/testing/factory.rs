//! A space's factory record, written as the device that creates the factory space writes it
//! (RFC 0013, "The factory space", **Finding it.**), with the SDK's own write: the tests of the
//! reading and of the write path's refusal need one, with a `createdAt` of their choosing. And a
//! rule written into a factory space with its change record, through the store's write path, for
//! the tests of what a factory space holds.

use nocentraldb::{ObjectId, RichText, Value};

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

/// Writes the text of the part `config` into the open factory space `space`, with its
/// `factoryChange`, through `Opened::write`.
pub async fn write_config(opened: &Opened, space: &SpaceId) {
    opened
        .write(space, |w| {
            w.create(
                "factoryText",
                [
                    ("part", Value::from("config")),
                    ("body", RichText::from_markdown("# Config\n")),
                    ("version", Value::from("0123456789abcdef")),
                    ("createdAt", Value::from("2026-12-25T10:00:00Z")),
                ],
            )?;
            w.create(
                "factoryChange",
                [
                    ("target", Value::from("config")),
                    ("version", Value::from("0123456789abcdef")),
                    ("diff", Value::from("")),
                    ("why", Value::from("A rule of the test.")),
                    ("source", Value::from("person")),
                    ("by", Value::from("a member")),
                    ("at", Value::from("2026-12-25T10:00:00Z")),
                ],
            )
            .map(drop)
        })
        .await
        .expect("the rule is written with its change record");
}

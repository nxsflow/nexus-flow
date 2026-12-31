//! The repository's side of its join to a coordination (RFC 0013, "The coordination join lives in
//! the spaces"): `nxs space create-coordination` and `join-coordination` write a
//! `spaceCoordination` record into the repository space together with the coordination space's
//! `requestsRepository` record (`crate::requests`), and `leave-coordination` sets `left` on the
//! records that name that coordination. The repository's coordination is the newest record whose
//! `left` is unset, ordered by `at`, then by object id, so a reader that holds only the repository
//! space, such as a coder, sees it.

use nocentraldb::{Object, Value};

use crate::id::SpaceId;
use crate::members;
use crate::opened::Opened;
use crate::write::WriteError;

/// The collection, in the repository space.
pub const COLLECTION: &str = "spaceCoordination";

/// The index that finds a repository space's records.
const BY_AT: &str = "byAt";

/// The coordination of the repository space, the first open space, from the local copy; `None`
/// when no record without `left` names one, or the database holds none of the space yet.
pub async fn read(opened: &Opened) -> Result<Option<SpaceId>, nocentraldb::Error> {
    let Some((id, Some(_))) = opened.spaces().first() else {
        return Ok(None);
    };
    let records = opened.find(id, COLLECTION, BY_AT, Vec::new()).await?;
    Ok(records
        .iter()
        .filter(|o| !o.deleted() && !left(o))
        .max_by_key(|o| (text(o, "at"), o.id().to_string()))
        .and_then(|o| text(o, "space").parse().ok()))
}

/// Writes a record that the repository space, the first open space, joined `coordination`.
pub(crate) async fn write_joined(
    opened: &Opened,
    coordination: &SpaceId,
) -> Result<(), WriteError> {
    let Some((repository, _)) = opened.spaces().first() else {
        return Ok(());
    };
    let author = members::member_id(opened);
    let at = crate::tickets::time::now();
    let space = coordination.to_string();
    opened
        .write(repository, |w| {
            w.create(
                COLLECTION,
                [
                    ("space", Value::from(space.as_str())),
                    ("author", Value::from(author.as_str())),
                    ("at", Value::from(at.as_str())),
                ],
            )
            .map(drop)
        })
        .await?;
    Ok(())
}

/// Sets `left` on every record of the repository space, the first open space, that names
/// `coordination` and has not left it.
pub(crate) async fn write_left(opened: &Opened, coordination: &SpaceId) -> Result<(), WriteError> {
    let Some((repository, Some(_))) = opened.spaces().first() else {
        return Ok(());
    };
    let records = opened
        .find(repository, COLLECTION, BY_AT, Vec::new())
        .await?;
    let space = coordination.to_string();
    let ids: Vec<_> = records
        .iter()
        .filter(|o| !o.deleted() && !left(o) && text(o, "space") == space)
        .map(Object::id)
        .collect();
    if ids.is_empty() {
        return Ok(());
    }
    opened
        .write(repository, |w| {
            ids.iter()
                .try_for_each(|id| w.update(COLLECTION, *id, [("left", Value::from(true))]))
        })
        .await?;
    Ok(())
}

fn left(object: &Object) -> bool {
    object.get::<bool>("left").ok().flatten().unwrap_or(false)
}

fn text(object: &Object, name: &str) -> String {
    object
        .get::<&str>(name)
        .ok()
        .flatten()
        .unwrap_or_default()
        .to_owned()
}

//! Whether a ticket is in a dependency cycle (RFC 0002, "Derived state"): the in-memory walk over
//! `dependsOn`, RFC 0001's stop-gap until NoCentralDB computes reach (R7, NEX-41). A ticket is in
//! a cycle when the walk from its dependencies comes back to it. No edge is removed for it, as in
//! v1: the cycle is flagged on every ticket in it, and each of them is blocked.

use std::collections::BTreeSet;

use nocentraldb::{Object, ObjectId, Value};

use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;
use crate::tickets::TicketError;

/// Whether the stored ticket `object` of `space` is in a dependency cycle. A dependency that is
/// not in the local copy, such as a deleted one, ends the walk there.
pub(crate) async fn in_cycle(
    opened: &Opened,
    space: &SpaceId,
    object: &Object,
) -> Result<bool, TicketError> {
    let start = object.id();
    let mut seen = BTreeSet::new();
    let mut next = depends_on(object)?;
    while let Some(id) = next.pop() {
        if id == start {
            return Ok(true);
        }
        if !seen.insert(id) {
            continue;
        }
        if let Some(dep) = opened.get(space, TICKETS, id).await? {
            next.extend(depends_on(&dep)?);
        }
    }
    Ok(false)
}

/// The object ids `dependsOn` of the stored ticket `object` links.
fn depends_on(object: &Object) -> Result<Vec<ObjectId>, TicketError> {
    let mut list = Vec::new();
    for value in object.get::<&[Value]>("dependsOn")?.unwrap_or_default() {
        list.push(ObjectId::try_from(value)?);
    }
    Ok(list)
}

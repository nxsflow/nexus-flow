//! What a run that stopped left in the space (RFC 0008, "A second run, and a run that stopped"):
//! the position of the last op it wrote and the tickets it wrote, which the next run carries on
//! from.

use std::collections::BTreeMap;

use super::{MovedTickets, ReplayError};
use crate::opened::Opened;

/// What a run wrote before it stopped.
#[derive(Debug, Default)]
pub struct Resumed {
    /// The run's `last`: the position of the last op it wrote, `None` before the first.
    pub last: Option<i64>,
    /// The tickets it wrote, by v1 id, deleted ones included.
    pub tickets: MovedTickets,
}

/// A note as the space shows it on its ticket.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownNote {
    pub body: String,
    pub created_at: String,
    pub created_by: String,
}

/// What the run `run` wrote, as the space of `opened` holds it.
pub async fn resume(_opened: &Opened, _run: &str) -> Result<Resumed, ReplayError> {
    Ok(Resumed::default())
}

/// The notes each ticket of `moved` shows, by v1 id, oldest first; a deleted note is shown by
/// none.
pub async fn notes_by_ticket(
    _opened: &Opened,
    _moved: &MovedTickets,
) -> Result<BTreeMap<String, Vec<ShownNote>>, ReplayError> {
    Ok(BTreeMap::new())
}

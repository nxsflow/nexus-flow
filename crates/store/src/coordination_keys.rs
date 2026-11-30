//! The keys of the coordination space (RFC 0005, "Goal ids"; RFC 0009, "Request ids"): a goal's or
//! a request's key is its creating member's tag in the coordination space, a dot and a number, as
//! a ticket's is in a repository space (RFC 0002, "Ticket ids").
//!
//! **One numbering per tag.** [`mint`] gives the next key a member creates there: the highest
//! number among the keys with its tag across [`KEYED`], plus one, so the goal `cb.3` and a request
//! `cb.3` never both come from one member. NoCentralDB queries an index only with its whole
//! equality prefix fixed, and a goal has no index that fixes nothing, so the goals are read
//! through `byStatus`, once per status; a goal without a status, which only another client
//! writes, is not counted.
//!
//! **Resolving.** [`resolve`] finds the object an argument names in any collection of [`KEYED`]:
//! an object id, a key through each collection's `byKey`, or a key with `~` and the first digits
//! of one holder's object id. Two objects with one key, of one collection or of two, fail with
//! `ambiguous_key`, as two tickets do.
//!
//! `requestsRequest` is not declared yet (NEX-159), so [`KEYED`] holds the goals alone; the
//! requests join it, and the numbering, when they are declared.

use nocentraldb::{ObjectId, Value};

use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::{self, Key, KeyError, Minted};

/// The collection of the goals (RFC 0005, "The goal").
pub const GOALS: &str = "goalsGoal";

/// The collections of the coordination space whose objects carry a key, with one numbering per
/// tag across them all.
pub const KEYED: &[&str] = &[GOALS];

/// The index of the goals by status, the first of its fields fixed.
const GOALS_BY_STATUS: &str = "byStatus";

/// Every status a goal can have (RFC 0005, "Status").
const GOAL_STATUSES: &[&str] = &["proposed", "focus", "later", "reached", "dropped"];

/// An object of the coordination space that a key or an object id names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Keyed {
    /// Its collection, one of [`KEYED`].
    pub collection: &'static str,
    pub id: ObjectId,
}

/// The key of the next goal or request the database's member creates in the open coordination
/// space `space`. A freed tag is refused until the copy has synced or holds a key the member
/// created with it, as for a ticket.
pub async fn mint(opened: &Opened, space: &SpaceId) -> Result<Key, KeyError> {
    keys::mint_among(opened, space, every_key).await
}

/// The goal or request of the open coordination space `space` that `text` names.
pub async fn resolve(opened: &Opened, space: &SpaceId, text: &str) -> Result<Keyed, KeyError> {
    let (collection, id) = keys::resolve_among(opened, space, KEYED, text).await?;
    Ok(Keyed { collection, id })
}

/// The key of every goal of the open space `space` that holds one, with its creator; a text that
/// is no key is left out.
async fn every_key(opened: &Opened, space: &SpaceId) -> Result<Vec<Minted>, KeyError> {
    let mut keys = Vec::new();
    for status in GOAL_STATUSES {
        let goals = opened
            .find(space, GOALS, GOALS_BY_STATUS, vec![Value::from(*status)])
            .await?;
        for goal in &goals {
            if let Some(minted) = keys::minted(goal)? {
                keys.push(minted);
            }
        }
    }
    Ok(keys)
}

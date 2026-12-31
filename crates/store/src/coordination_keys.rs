//! The keys of the coordination space (RFC 0005, "Goal ids"; RFC 0009, "Request ids"; RFC 0014,
//! "The entry"): a goal's, a request's or a board entry's key is its creating member's tag in the
//! coordination space, a dot and a number, as a ticket's is in a repository space (RFC 0002,
//! "Ticket ids").
//!
//! **One numbering per tag.** [`mint`] gives the next key a member creates there: the highest
//! number among the keys with its tag across [`KEYED`], plus one, so the goal `cb.3` and a request
//! or an entry `cb.3` never both come from one member. NoCentralDB queries an index only with its
//! whole equality prefix fixed, and no collection has an index that fixes nothing. So the goals are
//! read through `byStatus`, once per status, the requests through `byTo`, once per repository
//! record and status, and the entries through `byState`, once per state; a goal without a status,
//! a request without a status or a `to`, or an entry without a state, which only another client
//! writes, is not counted.
//!
//! **Resolving.** [`resolve`] finds the object an argument names in any collection of [`KEYED`]:
//! an object id, a key through each collection's `byKey`, or a key with `~` and the first digits
//! of one holder's object id. Two objects with one key, of one collection or of two, fail with
//! `ambiguous_key`, as two tickets do.

use nocentraldb::{ObjectId, Value};

use crate::id::SpaceId;
use crate::opened::Opened;
use crate::requests::repositories;
use crate::tickets::keys::{self, Key, KeyError, Minted};

/// The collection of the goals (RFC 0005, "The goal").
pub const GOALS: &str = "goalsGoal";

/// The collection of the requests (RFC 0009, "The request").
pub const REQUESTS: &str = "requestsRequest";

/// The collection of the board's entries (RFC 0014, "The entry").
pub const ENTRIES: &str = "boardEntry";

/// The collections of the coordination space whose objects carry a key, with one numbering per
/// tag across them all.
pub const KEYED: &[&str] = &[GOALS, REQUESTS, ENTRIES];

/// The index of the entries by state, the first of its fields fixed.
const ENTRIES_BY_STATE: &str = "byState";

/// Every state an entry can have (RFC 0014, "The entry").
const ENTRY_STATES: &[&str] = &["open", "done", "closed"];

/// The index of the goals by status, the first of its fields fixed.
const GOALS_BY_STATUS: &str = "byStatus";

/// Every status a goal can have (RFC 0005, "Status").
const GOAL_STATUSES: &[&str] = &["proposed", "focus", "later", "reached", "dropped", "moved"];

/// The index of the requests by the repository asked and status, both fixed.
const REQUESTS_BY_TO: &str = "byTo";

/// Every status a request can have (RFC 0009, "Status").
const REQUEST_STATUSES: &[&str] = &["open", "accepted", "declined", "done"];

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

/// The key of every goal of the open space `space` that holds one, with its `createdBy`: the
/// coordination space's goals, and a repository space's, whose keys share one numbering with its
/// tickets (RFC 0013, "Goals"). A text that is no key is left out.
pub(crate) async fn goal_keys(opened: &Opened, space: &SpaceId) -> Result<Vec<Minted>, KeyError> {
    let mut keys = Vec::new();
    for status in GOAL_STATUSES {
        let goals = opened
            .find(space, GOALS, GOALS_BY_STATUS, vec![Value::from(*status)])
            .await?;
        for goal in &goals {
            keys.extend(keys::minted(goal, "createdBy")?);
        }
    }
    Ok(keys)
}

/// The key of every goal and request of the open space `space` that holds one, with its creator:
/// a goal's `createdBy`, a request's `openedBy`. A text that is no key is left out.
async fn every_key(opened: &Opened, space: &SpaceId) -> Result<Vec<Minted>, KeyError> {
    let mut keys = goal_keys(opened, space).await?;
    let repositories = opened
        .find(
            space,
            repositories::COLLECTION,
            repositories::BY_NAME,
            Vec::new(),
        )
        .await?;
    for repository in &repositories {
        for status in REQUEST_STATUSES {
            let equal = vec![Value::from(repository.id()), Value::from(*status)];
            for request in &opened.find(space, REQUESTS, REQUESTS_BY_TO, equal).await? {
                keys.extend(keys::minted(request, "openedBy")?);
            }
        }
    }
    for state in ENTRY_STATES {
        let entries = opened
            .find(space, ENTRIES, ENTRIES_BY_STATE, vec![Value::from(*state)])
            .await?;
        for entry in &entries {
            keys.extend(keys::minted(entry, "createdBy")?);
        }
    }
    Ok(keys)
}

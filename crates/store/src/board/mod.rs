//! The owner's board (RFC 0014): what waits for the owner, as entries in a coordination space,
//! each with a thread of replies. The command is `nxs needs-owner`; the collections, the seam and
//! the browser package keep the name `board` (RFC 0014, "Commands").
//!
//! **Posting.** [`post`] writes an entry for the repository a caller acts for, which `nxs` takes
//! from `nexus-flow.toml`, with its key minted in the coordination space's numbering and the
//! ticket's and the goal's snapshots copied (`snapshot`).
//!
//! **Reading.** [`list`] gives the board in its order, [`show`] one entry with its thread, and
//! [`for_ticket`] the open entries that name one ticket. In the board's first step (RFC 0014,
//! "The order of delivery") no entry is held and none has a head: every open entry with the
//! owner's turn is shown.
//!
//! **Changing.** [`reply`] adds to an entry's thread, and [`change`] marks it done, reopens or
//! closes it, or moves its priority, each by the [`rule`] of who may write what.
//!
//! **The ticket link.** [`set_ticket_link`] writes how a repository's ticket keys become links.

mod change;
mod error;
mod post;
mod read;
mod rule;
mod side;
mod snapshot;
mod ticket_link;
mod types;
mod watch;

pub use change::{change, reply};
pub use error::BoardError;
pub use post::post;
pub use read::{entry_link, for_ticket, list, show};
pub use rule::rule;
pub use ticket_link::{is_ticket_link, set_ticket_link};
pub use types::{
    BoardAction, BoardChange, BoardDetail, BoardEntry, BoardFilter, BoardPost, BoardReply,
    EntryGoal, EntryKind, EntryState, GoalChoice, GoalSource, GoalSpace, Held, HeldReason, Person,
    ReplyKind, Side, Turn,
};
pub use watch::{watch, BoardEvent, BoardWatch, EntryChange};

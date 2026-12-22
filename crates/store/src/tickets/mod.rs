//! The tickets module's part of the store (RFC 0002): a ticket's key, minted for a new ticket
//! and resolved from an argument ([`keys`]); creating a ticket ([`create`]), changing it
//! ([`update`]), claiming it ([`claim`]), closing and reopening it ([`close`], [`reopen`]),
//! archiving and unarchiving tickets with v1's cascades ([`archive`], [`unarchive`]), adding a
//! note to it ([`note`]), referring from it out of its space ([`reference`]), reading it as
//! `nxs ticket show` prints it ([`show`]), giving its branch name ([`branch`]), listing tickets
//! as `nxs ticket list` does ([`list`]), searching them as `nxs ticket search` does
//! ([`search`]) and reading one's history as `nxs ticket history` prints it ([`history`]).

mod archive;
pub mod branch;
pub mod check;
mod create;
mod error;
mod fields;
mod focus;
mod history;
pub mod keys;
mod lanes;
mod lifecycle;
mod list;
mod mentions;
mod notes;
mod pages;
mod rank;
pub(crate) mod reading;
mod refs;
pub(crate) mod request;
pub(crate) mod requested;
mod search;
mod show;
mod summary;
pub mod time;
mod types;
mod update;
mod work;

pub use archive::{archive, unarchive, ArchiveReason, BatchResult, RootOutcome};
pub use branch::branch;
pub use create::create;
pub(crate) use create::repository as repository_space;
pub use error::TicketError;
pub(crate) use focus::serving;
/// The canonical bytes of a v1 op, as a run of the move stores them, for the test helpers.
#[cfg(any(test, feature = "test-support"))]
pub(crate) use history::value::payload as op_payload;
pub use history::{history, History, V1Change, V1Value, WAITS_FOR};
pub use lifecycle::{claim, close, reopen};
pub use list::{list, next};
pub use notes::note;
pub use refs::reference;
pub use search::search;
pub(crate) use show::on_main;
pub use show::{key_of, show};
pub use types::{
    Derived, Edge, Focus, FocusGoal, GoalReference, Holder, NewNote, NewReference, NewTicket,
    NewWork, NextPage, Note, Reference, Ticket, TicketClose, TicketQuery, TicketRequest,
    TicketUpdate, WorkLink,
};
pub use update::update;
pub use work::work;

#[cfg(test)]
mod tests;

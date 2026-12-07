//! The tickets module's part of the store (RFC 0002): a ticket's key, minted for a new ticket
//! and resolved from an argument ([`keys`]); creating a ticket ([`create`]), changing it
//! ([`update`]), claiming it ([`claim`]), closing and reopening it ([`close`], [`reopen`]),
//! archiving and unarchiving tickets with v1's cascades ([`archive`], [`unarchive`]), adding a
//! note to it ([`note`]), referring from it out of its space ([`reference`]), reading it as
//! `nxs ticket show` prints it ([`show`]), giving its branch name ([`branch`]), listing tickets
//! as `nxs ticket list` does ([`list`]) and searching them as `nxs ticket search` does
//! ([`search`]).

mod archive;
pub mod branch;
pub mod check;
mod create;
mod error;
mod fields;
pub mod keys;
mod lanes;
mod lifecycle;
mod list;
mod mentions;
mod notes;
mod pages;
mod rank;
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
pub use error::TicketError;
pub use lifecycle::{claim, close, reopen};
pub use list::{list, next};
pub use notes::note;
pub use refs::reference;
pub use search::search;
pub(crate) use show::on_main;
pub use show::{key_of, show};
pub use types::{
    Derived, Edge, FocusGoal, GoalReference, Holder, NewNote, NewReference, NewTicket, NewWork,
    NextPage, Note, Reference, Ticket, TicketClose, TicketQuery, TicketRequest, TicketUpdate,
    WorkLink,
};
pub use update::update;
pub use work::work;

#[cfg(test)]
mod tests;

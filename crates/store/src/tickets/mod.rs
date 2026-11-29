//! The tickets module's part of the store (RFC 0002): a ticket's key, minted for a new ticket
//! and resolved from an argument ([`keys`]); creating a ticket ([`create`]), changing it
//! ([`update`]), claiming it ([`claim`]), closing and reopening it ([`close`], [`reopen`]),
//! adding a note to it ([`note`]), reading it as `nxs ticket show` prints it ([`show`]) and
//! listing tickets as `nxs ticket list` does ([`list`]).

pub mod check;
mod create;
mod error;
mod fields;
pub mod keys;
mod lifecycle;
mod list;
mod notes;
mod pages;
mod rank;
mod show;
mod summary;
pub mod time;
mod types;
mod update;
mod work;

pub use create::create;
pub use error::TicketError;
pub use lifecycle::{claim, close, reopen};
pub use list::list;
pub use notes::note;
pub(crate) use show::on_main;
pub use show::show;
pub use types::{
    Derived, Edge, FocusGoal, Holder, NewNote, NewTicket, NewWork, Note, Reference, Ticket,
    TicketClose, TicketPage, TicketQuery, TicketRequest, TicketUpdate, WorkLink,
};
pub use update::update;
pub use work::work;

#[cfg(test)]
mod tests;

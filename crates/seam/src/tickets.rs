//! The tickets module on the seam (RFC 0002, "Commands, JSON and the seam"): an open engine
//! creates a ticket, changes it, claims, closes and reopens it, links work to it, adds a note to
//! it, reads one back and lists them, the counterparts of `nxs ticket create`, `update`, `claim`,
//! `close`, `reopen`, `work`, `note`, `show` and `list`, with the derived state computed in the
//! store. A note is append-only: the seam has no symbol that changes or deletes one.

use nexus_flow_store::tickets::{
    self, NewNote, NewTicket, NewWork, Note, Ticket, TicketClose, TicketPage, TicketQuery,
    TicketUpdate,
};

use crate::engine::{Engine, Error};

impl Engine {
    /// Creates `ticket` in the repository space, after the checks of RFC 0002, with a key minted
    /// for it, as one change; returns it as [`Engine::ticket`] reads it. A refusal names its
    /// problem and writes nothing.
    pub async fn ticket_create(&self, ticket: NewTicket) -> Result<Ticket, Error> {
        Ok(tickets::create(&self.opened, ticket).await?)
    }

    /// Writes `update` to the ticket of the repository space `key` names, by key or object id:
    /// the fields it sets and the edges and labels it adds and removes, after the checks of
    /// RFC 0002, as one change; returns it as [`Engine::ticket`] reads it. A refusal names its
    /// problem and writes nothing.
    pub async fn ticket_update(&self, key: &str, update: TicketUpdate) -> Result<Ticket, Error> {
        Ok(tickets::update(&self.opened, key, update).await?)
    }

    /// Claims the ticket `key` names, by key or object id: sets it `in_progress` and its assignee
    /// to `assignee`, `member:<member id>` or `account:<account fingerprint>`, or to the member
    /// the engine runs as when `None`, as one change (RFC 0002, "Who holds a ticket"). A closed
    /// ticket is reopened first. Returns it as [`Engine::ticket`] reads it.
    pub async fn ticket_claim(&self, key: &str, assignee: Option<&str>) -> Result<Ticket, Error> {
        Ok(tickets::claim(&self.opened, key, assignee.map(str::to_owned)).await?)
    }

    /// Closes the ticket `key` names, by key or object id, with `close`'s reason and resolution,
    /// `done` by default, as one change (RFC 0002, "Statuses, closing and reopening"): `done`
    /// needs a work link, `replaced` the ticket that carries the work on. Returns it as
    /// [`Engine::ticket`] reads it. A refusal writes nothing.
    pub async fn ticket_close(&self, key: &str, close: TicketClose) -> Result<Ticket, Error> {
        Ok(tickets::close(&self.opened, key, close).await?)
    }

    /// Reopens the closed ticket `key` names, by key or object id: clears its resolution,
    /// replacement and closing time, keeps its work links, and adds `reason` as a note, as one
    /// change. Returns it as [`Engine::ticket`] reads it. A refusal writes nothing.
    pub async fn ticket_reopen(&self, key: &str, reason: &str) -> Result<Ticket, Error> {
        Ok(tickets::reopen(&self.opened, key, reason.to_owned()).await?)
    }

    /// Adds `work` to the ticket `key` names, by key or object id, or updates its link with the
    /// same URL or branch, as one change (RFC 0002, "Work links"); recording a PR `closed`
    /// reopens a done ticket that no other work holds, with a note naming the PR. Returns the
    /// ticket as [`Engine::ticket`] reads it. A refusal writes nothing.
    pub async fn ticket_work(&self, key: &str, work: NewWork) -> Result<Ticket, Error> {
        Ok(tickets::work(&self.opened, key, work).await?)
    }

    /// Adds `note` to the ticket it names, by key or object id, as one change; returns the note
    /// as [`Engine::ticket`] lists it. A reply names a note of the same ticket. A refusal names
    /// its problem and writes nothing.
    pub async fn ticket_note(&self, note: NewNote) -> Result<Note, Error> {
        Ok(tickets::note(&self.opened, note).await?)
    }

    /// The ticket of the repository space `key` names, by key or object id, as `nxs ticket show`
    /// prints it.
    pub async fn ticket(&self, key: &str) -> Result<Ticket, Error> {
        Ok(tickets::show(&self.opened, key).await?)
    }

    /// The tickets of the repository space that `query` asks for, as `nxs ticket list` prints
    /// them: one page, each ticket with the fields of `list` and its derived state, and the
    /// fields `show` adds empty. A filter that names no status, type, sort or ticket is refused.
    pub async fn tickets(&self, query: TicketQuery) -> Result<TicketPage, Error> {
        Ok(tickets::list(&self.opened, query).await?)
    }
}

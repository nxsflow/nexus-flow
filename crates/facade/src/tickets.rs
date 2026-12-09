//! The tickets module on the seam (RFC 0002, "Commands, JSON and the seam"): an open engine
//! creates a ticket, changes it, claims, closes and reopens it, archives and unarchives tickets,
//! links work to it, refers from it out of its space, adds a note to it, reads one back, lists
//! them and searches them, the counterparts of `nxs ticket create`, `update`, `claim`, `close`,
//! `reopen`, `archive`, `unarchive`, `work`, `ref`, `note`, `show`, `branch`, `history`, `list`,
//! `mentioned-by`, the lanes, `next` among them, and `search`, with the derived state computed
//! in the store. A note is append-only: the seam has no symbol that changes or deletes one.

use nexus_flow_store::tickets::{
    self, BatchResult, History, NewNote, NewReference, NewTicket, NewWork, NextPage, Note, Ticket,
    TicketClose, TicketQuery, TicketUpdate,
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

    /// Archives each ticket `keys` names, by key or object id, with v1's cascade down (RFC 0002,
    /// "Statuses, closing and reopening"): a closed ticket and its whole subtree, only when every
    /// ticket in it is closed or archived already. Each root succeeds or fails on its own, with
    /// v1's reason; a failing root writes nothing of its subtree, and the batch is one change.
    pub async fn ticket_archive(&self, keys: &[String]) -> Result<BatchResult, Error> {
        Ok(tickets::archive(&self.opened, keys).await?)
    }

    /// Unarchives each archived ticket `keys` names, by key or object id, with v1's cascade up:
    /// every archived ticket above it, never its children. Each root succeeds or fails on its
    /// own, and the batch is one change.
    pub async fn ticket_unarchive(&self, keys: &[String]) -> Result<BatchResult, Error> {
        Ok(tickets::unarchive(&self.opened, keys).await?)
    }

    /// Adds `work` to the ticket `key` names, by key or object id, or updates its link with the
    /// same URL or branch, as one change (RFC 0002, "Work links"); recording a PR `closed`
    /// reopens a done ticket that no other work holds, with a note naming the PR. Returns the
    /// ticket as [`Engine::ticket`] reads it. A refusal writes nothing.
    pub async fn ticket_work(&self, key: &str, work: NewWork) -> Result<Ticket, Error> {
        Ok(tickets::work(&self.opened, key, work).await?)
    }

    /// Adds `reference` to the ticket `key` names, by key or object id, or removes the ticket's
    /// reference of its kind to its target, as one change (RFC 0002, "References out of the
    /// space"): a `cites` reference to a ticket of another repository space, named as
    /// `<space id>/<object id>` or by a key of another space the member holds; `serves` is refused
    /// until goals are targets. Returns the ticket as [`Engine::ticket`] reads it, each reference
    /// with its state for this member. A refusal writes nothing.
    pub async fn ticket_ref(&self, key: &str, reference: NewReference) -> Result<Ticket, Error> {
        Ok(tickets::reference(&self.opened, key, reference).await?)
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

    /// The branch name of the ticket of the repository space `key` names, by key or object id,
    /// as `nxs ticket branch` prints it (RFC 0002, "Ticket ids"): the key, a hyphen, and a slug
    /// of the title of at most 40 characters, with no person in it.
    pub async fn ticket_branch(&self, key: &str) -> Result<String, Error> {
        Ok(tickets::branch(&self.opened, key).await?)
    }

    /// The history of the ticket of the repository space `key` names, by key or object id, as
    /// `nxs ticket history` prints it (RFC 0002, "Commands, JSON and the seam"; RFC 0008, "The
    /// migration records"): a moved ticket's v1 part from its migration records, oldest first,
    /// with each op's v1 author, time and change; `None` for a ticket made in v2. The changes
    /// made in v2 wait for R6, which `waits_for` names.
    pub async fn ticket_history(&self, key: &str) -> Result<History, Error> {
        Ok(tickets::history(&self.opened, key).await?)
    }

    /// The tickets of the repository space that `query` asks for, as `nxs ticket list`, the
    /// lanes and `nxs ticket mentioned-by` print them: one page of the lane the query names, or of every unarchived ticket,
    /// each ticket with the fields of `list` and its derived state, and the fields `show` adds
    /// empty. A filter that names no lane, status, type, sort, time or ticket is refused.
    pub async fn tickets(&self, query: TicketQuery) -> Result<NextPage, Error> {
        Ok(tickets::list(&self.opened, query).await?)
    }

    /// The lane `next` at the query's `now`, as `nxs ticket next` prints it: the ready tickets
    /// and the claimed ones nothing holds up, tiered as v1 tiers them under the default sort,
    /// then narrowed by the query's filters and cut into its page; the query's `lane` is
    /// ignored.
    pub async fn ticket_next(&self, query: TicketQuery) -> Result<NextPage, Error> {
        Ok(tickets::next(&self.opened, query).await?)
    }

    /// The tickets of the repository space whose title, description, design, acceptance
    /// criteria or notes hold `text`, ignoring case, as `nxs ticket search` prints them: each
    /// with the fields of `list` and its derived state, and the fields `show` adds empty; the
    /// ready and claimed tickets first, then the blocked, the deferred, those whose readiness is
    /// not known and the closed ones. Deleted and archived tickets are not found.
    pub async fn ticket_search(&self, text: &str) -> Result<Vec<Ticket>, Error> {
        Ok(tickets::search(&self.opened, text).await?)
    }
}

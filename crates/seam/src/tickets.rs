//! The tickets module on the seam (RFC 0002, "Commands, JSON and the seam"): an open engine
//! creates a ticket, changes one and reads one back, the counterparts of `nxs ticket create`,
//! `nxs ticket update` and `nxs ticket show`, with the derived state computed in the store.

use nexus_flow_store::tickets::{self, NewTicket, Ticket, TicketUpdate};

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

    /// The ticket of the repository space `key` names, by key or object id, as `nxs ticket show`
    /// prints it.
    pub async fn ticket(&self, key: &str) -> Result<Ticket, Error> {
        Ok(tickets::show(&self.opened, key).await?)
    }
}

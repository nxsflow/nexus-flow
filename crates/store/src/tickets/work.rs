//! Linking work to a ticket (RFC 0002, "Work links").

use super::{NewWork, Ticket, TicketError};
use crate::opened::Opened;

/// Adds `work` to the ticket `key` names, or updates its link with the same URL or branch.
pub async fn work(_opened: &Opened, _key: &str, _work: NewWork) -> Result<Ticket, TicketError> {
    Err(TicketError::Database {
        message: "not built yet".to_owned(),
    })
}

//! A repository's ticket link (RFC 0014, "The ticket link"): how the keys of a repository whose
//! tickets live outside nexus-flow become links. [`set_ticket_link`] writes it on the records of
//! the repository acted for, `nxs repository set --ticket-link`, and an empty template clears it.
//! A template must start with `https://` and hold `{ticket}`, refused with `ticket_link_invalid`
//! otherwise. Any writer of the coordination space may set it, pm included; the link is shown and
//! never fetched.

use nocentraldb::Value;

use super::side::Board;
use super::BoardError;
use crate::opened::Opened;
use crate::requests::repositories::{self, COLLECTION};
use crate::requests::{Repository, RequestError};

/// Sets the ticket link of the repository `own` to `template`, or clears it when `template` is
/// empty; returns the repository as its record holds it now.
pub async fn set_ticket_link(
    opened: &Opened,
    own: &Repository,
    template: &str,
) -> Result<Repository, BoardError> {
    let template = template.trim();
    if !template.is_empty() && !is_ticket_link(template) {
        return Err(BoardError::TicketLinkInvalid {
            text: template.to_owned(),
        });
    }
    let board = Board::of(opened).await?;
    let records = board.records_of(&own.space);
    if records.is_empty() {
        return Err(RequestError::NotInGroup {
            space: own.space.clone(),
        }
        .into());
    }
    let value = if template.is_empty() {
        Value::clear()
    } else {
        Value::from(template)
    };
    opened
        .write(&board.id, |w| {
            for record in &records {
                w.update(COLLECTION, *record, [("ticketLink", value.clone())])?;
            }
            Ok(())
        })
        .await?;
    repositories::all(opened, &board.id)
        .await?
        .into_iter()
        .find(|r| r.repository.space == own.space)
        .map(|r| r.repository)
        .ok_or_else(|| {
            RequestError::NotInGroup {
                space: own.space.clone(),
            }
            .into()
        })
}

/// Whether `template` is a ticket link: it starts with `https://` and holds `{ticket}`.
pub fn is_ticket_link(template: &str) -> bool {
    template.starts_with("https://")
        && template.contains("{ticket}")
        && !template.contains(char::is_whitespace)
}

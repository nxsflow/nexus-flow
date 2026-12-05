//! Linking a ticket to a request and unlinking it (RFC 0009, "From a request to tickets").
//!
//! **Linking.** [`link_request`] sets the `request` reference of a ticket of the repository space
//! to a request of the coordination space, replacing the one it named before. When the request
//! names a goal and the ticket serves none, the same change makes the ticket serve that goal, so
//! it is ranked by the request's goal in its own repository; a goal the copy does not hold is
//! left out. The receiving pm links the tickets
//! that serve a request, the requesting pm those that wait for it; the ticket's JSON tells them
//! apart by its `relation`.
//!
//! **Unlinking.** [`unlink_request`] clears the reference; a ticket that names no request is
//! refused with [`RequestError::NotLinked`]. It leaves the `serves` reference a link wrote.
//!
//! Both print the ticket as `nxs ticket show` does, and refuse a role session before anything is
//! read. A refusal writes nothing.

use nocentraldb::{ObjectId, Reference};

use super::read::resolve;
use super::side::{refuse_role_session, Group};
use super::{Repository, RequestError};
use crate::coordination_keys::REQUESTS;
use crate::goals::refs as goals;
use crate::goals::GoalError;
use crate::opened::Opened;
use crate::tickets::request;
use crate::tickets::{Ticket, TicketError};

/// Links the ticket `ticket` to the request `request`, each by key or object id, as the
/// repository `own`; returns the ticket as `show` gives it.
pub async fn link_request(
    opened: &Opened,
    own: &Repository,
    request: &str,
    ticket: &str,
) -> Result<Ticket, RequestError> {
    let group = Group::of(opened).await?;
    if group.own(own).is_empty() {
        return Err(RequestError::NotInGroup {
            space: own.space.clone(),
        });
    }
    let id = resolve(opened, &group, request).await?;
    let goal = match opened
        .get(&group.id, REQUESTS, id)
        .await?
        .map(|object| object.get::<ObjectId>("goal"))
        .transpose()?
        .flatten()
    {
        Some(goal) => match goals::target(opened, &goal.to_string()).await {
            Ok(target) => Some(target),
            Err(GoalError::GoalNotFound { .. }) => None,
            Err(e) => return Err(RequestError::Ticket(TicketError::Goal(e))),
        },
        None => None,
    };
    let target = Reference::new(group.id.0, id);
    request::set(opened, ticket, target, goal)
        .await
        .map_err(RequestError::Ticket)
}

/// Clears the request of the ticket `ticket`, by key or object id; returns the ticket as `show`
/// gives it.
pub async fn unlink_request(opened: &Opened, ticket: &str) -> Result<Ticket, RequestError> {
    refuse_role_session(opened).await?;
    request::clear(opened, ticket)
        .await
        .map_err(RequestError::Ticket)?
        .ok_or_else(|| RequestError::NotLinked {
            ticket: ticket.to_owned(),
        })
}

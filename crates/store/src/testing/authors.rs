//! Who wrote a ticket, as it is stored: its `createdBy` and `updatedBy`. The seam's `Ticket` does
//! not carry them, so a test above the store that checks a ticket's author reads them here
//! (NXS-252).

use std::path::Path;

use crate::data_dir::DataDir;
use crate::member_select::RunAs;
use crate::open::Network;
use crate::opened::repository_on;
use crate::tickets::keys::TICKETS;

/// The stored `createdBy` and `updatedBy` of the ticket with the object id `ticket`, in the
/// repository space of the checkout at `repo`, read off the network by the member `run_as` names.
pub async fn ticket_authors(
    repo: &Path,
    data: &DataDir,
    run_as: RunAs,
    ticket: &str,
) -> (Option<String>, Option<String>) {
    let opened = repository_on(repo, data, run_as, Network::Offline)
        .await
        .expect("the repository opens");
    let (space, _) = &opened.spaces()[0];
    let object = opened
        .get(space, TICKETS, ticket.parse().expect("an object id"))
        .await
        .expect("the ticket reads")
        .expect("the ticket is stored");
    let text = |field| {
        object
            .get::<&str>(field)
            .expect("a text field")
            .map(str::to_owned)
    };
    (text("createdBy"), text("updatedBy"))
}

//! The tickets of a repository space whose `request` names one request (RFC 0009, "From a request
//! to tickets"), as `nxs request show` lists them: found through `byRequest`, whatever the
//! reference's state, each with its title and RFC 0002's derived "done" and "on main".

use nocentraldb::{Reference, Value};

use super::keys::TICKETS;
use super::summary::{derive, text};
use super::TicketError;
use crate::derived::on_main::Main;
use crate::id::SpaceId;
use crate::opened::Opened;

/// The index of the tickets by the request they name.
const BY_REQUEST: &str = "byRequest";

/// A ticket for a request: its object id, title, "done" and "on main".
pub(crate) struct Requested {
    pub(crate) id: String,
    pub(crate) title: String,
    pub(crate) done: bool,
    pub(crate) on_main: Option<bool>,
}

/// The tickets of the open repository space `space` whose `request` is `request`, in object-id
/// order.
pub(crate) async fn requested(
    opened: &Opened,
    space: &SpaceId,
    request: Reference,
) -> Result<Vec<Requested>, TicketError> {
    let main = Main::of(opened);
    let objects = opened
        .find(space, TICKETS, BY_REQUEST, vec![Value::from(request)])
        .await?;
    let mut found = Vec::new();
    for object in objects.iter().filter(|o| !o.deleted()) {
        let (done, on_main, _, _) = derive(opened, space, object, &main).await?;
        found.push(Requested {
            id: object.id().to_string(),
            title: text(object, "title")?.unwrap_or_default(),
            done,
            on_main,
        });
    }
    found.sort_by(|a, b| a.id.cmp(&b.id));
    Ok(found)
}

//! Whether a ticket's request blocks it (RFC 0009, "A request blocks the tickets that wait for
//! it"). A ticket that waits for a request is blocked while the request is anything but `done`;
//! one that serves it is never blocked by it. The block crosses spaces, so a reader reads the
//! request through the ticket's reference when its database holds the request, and otherwise
//! from a copy with the same `source` in an ad-hoc space it holds ([`copy`]). A reader that finds
//! neither cannot tell the relation or the status, and sees the ticket blocked: it errs on the
//! side of waiting.

use nocentraldb::{Object, Reference, Space, Value};

use crate::coordination_keys::REQUESTS;
use crate::members::ad_hoc;
use crate::members::MemberError;
use crate::opened::Opened;

/// The index that finds the copy of a request by the request it copies.
const BY_SOURCE: &str = "bySource";

/// Whether a ticket's request blocks it, with the request's `relation` and `status` as the
/// reader reads them, each `None` when the reader cannot tell it.
pub(crate) fn blocks(relation: Option<&str>, status: Option<&str>) -> bool {
    relation != Some("serves") && status != Some("done")
}

/// The first copy of the request `source` in an ad-hoc space the database holds, with the space
/// that holds it; `None` when no held ad-hoc space has one.
pub(crate) async fn copy(
    opened: &Opened,
    source: Reference,
) -> Result<Option<(Space, Object)>, MemberError> {
    for space in ad_hoc::held(opened).await? {
        let found = opened
            .find_in(&space, REQUESTS, BY_SOURCE, vec![Value::from(source)])
            .await?;
        if let Some(copy) = found.into_iter().find(|c| !c.deleted()) {
            return Ok(Some((space, copy)));
        }
    }
    Ok(None)
}

#[cfg(test)]
mod tests {
    use super::blocks;

    #[test]
    fn a_waiting_ticket_is_blocked_until_its_request_is_done() {
        for status in ["open", "accepted", "declined"] {
            assert!(blocks(Some("waits"), Some(status)), "{status}");
        }
        assert!(!blocks(Some("waits"), Some("done")));
    }

    #[test]
    fn a_serving_ticket_is_never_blocked() {
        for status in [None, Some("open"), Some("done")] {
            assert!(!blocks(Some("serves"), status), "{status:?}");
        }
    }

    #[test]
    fn a_reader_that_cannot_tell_the_status_sees_the_ticket_blocked() {
        assert!(blocks(None, None));
        assert!(blocks(Some("waits"), None));
        assert!(!blocks(None, Some("done")), "a done request blocks nothing");
    }
}

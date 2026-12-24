//! pm's request without a scan on the seam (RFC 0011, "Joining the person's account without a
//! scan", "Public surfaces this RFC brings"): the counterpart of `nxs session request-pairing`, a
//! handle whose events are the lines the command prints.

use std::time::Duration;

use nexus_flow_store::session::{self, PairingRequested, SessionError};

use crate::engine::{Engine, Error};

impl Engine {
    /// Asks the account `identity`, 64 hex digits, to pair pm's session this engine runs as,
    /// through the account's pairing mailbox at the session's relay, and returns the handle whose
    /// events say what becomes of it: [`PairingEvent::Waiting`](crate::PairingEvent::Waiting)
    /// with when the request lapses, then
    /// [`PairingEvent::Challenged`](crate::PairingEvent::Challenged) with the two words the session
    /// shows once a device of the account challenged it, then
    /// [`PairingEvent::Paired`](crate::PairingEvent::Paired) with the session's invitation, which
    /// carries the account's certificate, once that device accepted. The SDK keeps
    /// the request in this process only, so the handle must be held until the last event.
    ///
    /// `timeout` bounds the wait for an answer; once it runs out the request is withdrawn and
    /// the wait fails with [`SessionError::Expired`], as a request that lapsed does. A declined
    /// request is [`SessionError::Declined`], a relay that holds no mailbox for the account
    /// [`SessionError::NoMailbox`], a mailbox record that does not hold for the identity
    /// [`SessionError::MailboxDoesNotHold`]. A role session is [`SessionError::RoleSession`], a pm
    /// paired already [`SessionError::NotWaiting`], and an engine on the device's member is no
    /// session.
    pub async fn request_pairing(
        &self,
        identity: &str,
        timeout: Option<Duration>,
    ) -> Result<PairingRequested<'_>, Error> {
        session::request_pairing(&self.opened, identity, timeout)
            .await
            .map_err(pairing)
    }
}

/// A session's error on the way to its pairing, as the seam's.
pub(crate) fn pairing(e: SessionError) -> Error {
    match e {
        SessionError::Open(e) => Error::Open(e),
        e => Error::Pairing(e),
    }
}

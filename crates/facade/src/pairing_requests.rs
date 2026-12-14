//! The account's pairing requests on the seam (RFC 0001, "Pairing through the relay", "The
//! library seam"; RFC 0011, "The person accepts"): the counterpart of `nxs member requests`, so an
//! app such as manufakt.io's shows and answers a new device's request and a pm session's without
//! reaching the SDK.

use std::time::Duration;

use nexus_flow_store::pairing_requests::{self, PairingRequests};

use crate::engine::{Engine, Error};

impl Engine {
    /// Follows the account's pairing mailbox while the returned handle is held, once this
    /// device's sync has caught up within `timeout`: the open requests, a new device's and a pm
    /// session's alike, each with its kind, its fingerprint as digits, its times and the two
    /// positions whose words accept it. Only a device that holds the account key and syncs
    /// through a relay follows the mailbox; any other database is refused, and nothing waits.
    pub async fn pairing_requests(
        &mut self,
        timeout: Option<Duration>,
    ) -> Result<PairingRequests<'_>, Error> {
        Ok(pairing_requests::follow(&mut self.opened, timeout).await?)
    }
}

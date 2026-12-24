//! What becomes of a browser's own database opened for pairing once its request ends (NXS-607,
//! NXS-608; RFC 0012, "A browser that is not yet a device asks by itself" and "manufakt.io's
//! constraints for the page", point 3), decided natively so it is tested: the request is
//! withdrawn at the relay, so the account's devices stop showing it, and the database is
//! discarded, unless it is a device of an account, which is never discarded. The bindings then
//! close the engine and delete the database with its keys.

use nexus_flow_facade::{AccountPairingRequest, Engine, Error, PairingError};

use crate::{failure, Failure};

/// What [`end_pairing`] decided for the engine's database.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingEnd {
    /// The database waits to be paired no more and holds no account: the bindings close and
    /// delete it.
    Discard,
    /// The database is a device of an account, the account's own or one paired into it: it stays.
    Device,
}

/// Ends the pairing of `engine`'s database: withdraws `request`, the request the engine posted in
/// this page, when there is one, and says whether the database may be discarded. A database that
/// is a device of an account is [`PairingEnd::Device`] and nothing is withdrawn. A request the
/// relay could not withdraw is the failure `withdraw()` rejects with, and nothing is to be
/// discarded.
pub async fn end_pairing(
    engine: &Engine,
    request: Option<&AccountPairingRequest>,
) -> Result<PairingEnd, Failure> {
    if engine.account_identity().is_some() {
        return Ok(PairingEnd::Device);
    }
    if let Some(request) = request {
        match request.withdraw().await {
            Ok(()) | Err(PairingError::Expired) => {}
            Err(e) => return Err(failure(&Error::RelayPairing(e))),
        }
    }
    Ok(PairingEnd::Discard)
}

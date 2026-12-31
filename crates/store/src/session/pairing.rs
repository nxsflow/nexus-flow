//! pm's session, paired once into the account of the developer who commissions it (RFC 0001,
//! "Starting pm"; NoCentralDB RFC 0010, "Adding a device or an agent to an account").
//!
//! [`start_pairing`] starts pm's session as a role session starts, but opens its member's database
//! for pairing as an agent (`OpenOptions::pairing()`), and marks its folder so that every later
//! open opens it as an agent too (`crate::member_select::SessionFiles::agent`). Its pairing
//! request is the member's invitation without a certificate: public keys, nothing secret. A
//! device of the account answers it (`crate::members::pair`), and [`complete_pairing`] completes
//! the pairing with that answer: pm then holds the account's certificate, never its key, and its
//! invitation carries that certificate, which the device adds with `nxs member add --role pm`.

use nocentraldb::{ErrorCode, PairingAnswer};

use super::{open_new, Kind, SessionError, Started};
use crate::data_dir::DataDir;
use crate::id::SessionId;
use crate::open::InitError;
use crate::opened::Opened;
use std::path::Path;

/// What `nxs session start --role pm --pairing` prints (RFC 0001, "Public surfaces this RFC
/// brings").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingStarted {
    /// The session's id, the name of its folder, as `NXS_SESSION` names it.
    pub session: SessionId,
    /// The session member's id, 64 hex digits, which pairing keeps (`Db::member()`).
    pub member: String,
    /// The pairing request (`ncdb-invite-…`): the member's public keys, without a certificate.
    pub pairing_request: String,
}

/// Starts pm's session for the repository at or above `dir`, in the data directory `data`, which
/// must lie outside it: creates its member as an agent waiting to be paired, and returns its
/// pairing request.
pub async fn start_pairing(dir: &Path, data: &DataDir) -> Result<PairingStarted, SessionError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let (session, member, pairing_request) = open_new(dir, data, Kind::PairingAgent).await?;
    Ok(PairingStarted {
        session,
        member,
        pairing_request,
    })
}

/// Completes the pairing of the pm session whose member's database `opened` is, with the
/// `response` a device of the account gave, and returns the session with its invitation, which
/// now carries the account's certificate. A response that is not this member's, or no response
/// at all, changes nothing; a role session, or a pm already paired, is not waiting to be paired.
pub async fn complete_pairing(opened: &Opened, response: &str) -> Result<Started, SessionError> {
    let session = opened.session().cloned().ok_or(SessionError::NotASession)?;
    if !opened.session_files().is_some_and(|files| files.is_agent()) {
        return Err(SessionError::NotWaiting { session });
    }
    let answer: PairingAnswer =
        response
            .trim()
            .parse()
            .map_err(|e: nocentraldb::Error| SessionError::Pairing {
                message: e.to_string(),
            })?;
    if let Err(e) = opened.db().account().complete_pairing(&answer).await {
        return Err(match e.code() {
            ErrorCode::NotAllowed => SessionError::NotWaiting { session },
            ErrorCode::InvalidValue | ErrorCode::InvalidCertificate => SessionError::Pairing {
                message: e.to_string(),
            },
            _ => SessionError::Open(InitError::from(e)),
        });
    }
    let invitation = opened.db().invitation().await.to_string();
    Ok(Started {
        session,
        member: opened.db().member().to_string(),
        invitation,
    })
}

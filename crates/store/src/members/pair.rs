//! Pairing an agent into this device's account (RFC 0001, "Starting pm"): `nxs member pair
//! <request>` answers the pairing request of a pm session (`crate::session::start_pairing`), as
//! NoCentralDB's `account.pair` with kind `agent` does (NoCentralDB RFC 0010, "Adding a device or
//! an agent to an account"). The answer certifies pm as an agent of the account and carries no
//! account key. Only a member that holds the account key pairs: a device of the account, not an
//! agent or a session.

use nocentraldb::{Error as SdkError, Invitation, PairKind};

use super::MemberError;
use crate::opened::Opened;

/// Answers the pairing request `request` of an agent with the account of the member `opened`
/// runs as, and returns the response the agent completes its pairing with. The agent joins no
/// space by being paired: the device adds it with `nxs member add --role pm`.
pub async fn pair(opened: &Opened, request: &str) -> Result<String, MemberError> {
    let invitation: Invitation =
        request
            .trim()
            .parse()
            .map_err(|e: SdkError| MemberError::NotAnInvitation {
                message: e.to_string(),
            })?;
    let paired = opened
        .db()
        .account()
        .pair(PairKind::Agent, &invitation)
        .await?;
    Ok(paired.answer.to_string())
}

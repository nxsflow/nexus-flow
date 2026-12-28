//! The account, signed for the session (NXS-607; RFC 0012, "The account, signed for the
//! session"): the page signs the identity of the account it is a device of under the link's `key`,
//! which only the page and the session hold, so that manufakt.io's backend can carry the identity
//! to the session but never write one. `sig` is HMAC-SHA256 under the 32 bytes of `key` over
//! "nexus-flow-session-v1", a line feed and `identity=<identity>&member=<member>&code=<code>`, an
//! absent code written empty; `id`, under which the backend keeps it, is the first 16 bytes of
//! HMAC-SHA256 under `key` over "nexus-flow-session-id-v1". Both are base64url without padding.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use serde::Serialize;

use crate::hand_over::hmac;
use crate::Failure;

/// What the signed text starts with.
const SIGNED_PREFIX: &str = "nexus-flow-session-v1\n";

/// What `id` is computed over.
const ID_INPUT: &str = "nexus-flow-session-id-v1";

/// What `signSessionAccount` resolves with: the `id` the backend keeps the signed identity under,
/// and its `sig`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionAccount {
    pub id: String,
    pub sig: String,
}

/// Signs the account `identity` for the session whose member id is `member` and whose device code
/// is `code`, under the link's `key`; `invalid` when `key` is not 32 bytes of base64url without
/// padding.
pub fn sign_session_account(
    key: &str,
    identity: &str,
    member: &str,
    code: Option<&str>,
) -> Result<SessionAccount, Failure> {
    let key = URL_SAFE_NO_PAD
        .decode(key)
        .ok()
        .filter(|key| key.len() == 32)
        .ok_or_else(|| Failure {
            kind: "invalid",
            message: "key is not the link's key of 32 bytes in base64url".to_owned(),
            code: None,
        })?;
    let signed = format!(
        "{SIGNED_PREFIX}identity={identity}&member={member}&code={}",
        code.unwrap_or_default()
    );
    let sig = URL_SAFE_NO_PAD.encode(hmac(&key, signed.as_bytes()));
    let id = URL_SAFE_NO_PAD.encode(&hmac(&key, ID_INPUT.as_bytes())[..16]);
    Ok(SessionAccount { id, sig })
}

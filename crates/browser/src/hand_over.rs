//! The page's hand-off to `nxs` (NXS-564; RFC 0012, "The browser joins", "The signed messages"):
//! the database's invitation, signed for the loopback under the run's `mac`, which the page holds
//! and hands the package only for the call. The message is `v=1&dir=to-nxs&state=<state>&
//! invitation=<invitation>&sig=<sig>`, each value percent-encoded before it is signed, and `sig`
//! the HMAC-SHA256 under the 32 bytes `mac` gives of "nexus-flow-connect-v1\n" and the text before
//! `&sig=`, base64url without padding. It goes to the loopback's IP literal, never `localhost`.

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use sha2::{Digest, Sha256};

use crate::Failure;

/// What the signed input of every message starts with.
const SIGNED_PREFIX: &str = "nexus-flow-connect-v1\n";

/// The message that hands `invitation` to the loopback of the run `state`, signed under `mac`;
/// `invalid` when `mac` is not 32 bytes of base64url.
pub fn hand_over_message(state: &str, invitation: &str, mac: &str) -> Result<String, Failure> {
    let key = URL_SAFE_NO_PAD
        .decode(mac)
        .ok()
        .filter(|key| key.len() == 32)
        .ok_or_else(|| Failure {
            kind: "invalid",
            message: "mac is not the run's key of 32 bytes in base64url".to_owned(),
            code: None,
        })?;
    let signed = form_urlencoded::Serializer::new(String::new())
        .append_pair("v", "1")
        .append_pair("dir", "to-nxs")
        .append_pair("state", state)
        .append_pair("invitation", invitation)
        .finish();
    let input = format!("{SIGNED_PREFIX}{signed}");
    let sig = URL_SAFE_NO_PAD.encode(hmac(&key, input.as_bytes()));
    Ok(format!("{signed}&sig={sig}"))
}

/// The loopback's `/pair` on `port`.
pub fn loopback_url(port: u16) -> String {
    format!("http://127.0.0.1:{port}/pair")
}

/// The browser blocked the request to the loopback, or the person denied the permission: the
/// page takes the fallback's new tab.
pub fn loopback_blocked(message: &str) -> Failure {
    Failure {
        kind: "loopback-blocked",
        message: message.to_owned(),
        code: None,
    }
}

/// HMAC-SHA256 (RFC 2104) of `message` under `key`, a key of at most one block.
pub(crate) fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    block[..key.len()].copy_from_slice(key);
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// What `handOver` resolves with: the loopback's answer, once the pairing ended. `status` is 200
/// when `nxs` paired the browser, 400 when it refused the message, 502 when the pairing failed;
/// `text` says so for a person. The page learns that it was paired from its wait, and uses the
/// answer only to stop waiting early.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct HandOverAnswer {
    pub status: u16,
    pub text: String,
}

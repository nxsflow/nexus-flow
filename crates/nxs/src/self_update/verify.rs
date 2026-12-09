//! The two gates a release passes before it is installed, both fail-closed as in v1: its SHA-256
//! must match the digest `/updater` gave (integrity), and its minisign signature must verify under
//! the public key compiled into the binary (authenticity). There is no path that installs on the
//! digest alone, and a binary without a key verifies nothing.

use minisign_verify::{PublicKey, Signature};
use sha2::{Digest, Sha256};

use super::UpdateError;

/// The release signing key, compiled in from `NXF_MINISIGN_PUBKEY` when the release is built, as
/// v1's is. Unset in a local or development build.
const EMBEDDED_PUBLIC_KEY: Option<&str> = option_env!("NXF_MINISIGN_PUBKEY");

/// The public key compiled into this binary; `None` when the build had none, or an empty one.
pub fn embedded_public_key() -> Option<&'static str> {
    EMBEDDED_PUBLIC_KEY.filter(|k| !k.trim().is_empty())
}

/// Checks `bytes` against `sha256` and then against the minisign `signature` (the full `.minisig`
/// text) under `public_key`. `None` for the key refuses with [`UpdateError::NoKey`].
pub fn verify_artifact(
    bytes: &[u8],
    sha256: &str,
    signature: &str,
    public_key: Option<&str>,
) -> Result<(), UpdateError> {
    let public_key = public_key.ok_or(UpdateError::NoKey)?;
    let actual = sha256_hex(bytes);
    if !actual.eq_ignore_ascii_case(sha256.trim()) {
        return Err(UpdateError::Sha256Mismatch {
            expected: sha256.trim().to_lowercase(),
            actual,
        });
    }
    let key = PublicKey::decode(public_key.trim())
        .or_else(|_| PublicKey::from_base64(public_key.trim()))
        .map_err(|e| UpdateError::Signature(format!("malformed public key: {e}")))?;
    let signature = Signature::decode(signature)
        .map_err(|e| UpdateError::Signature(format!("malformed signature: {e}")))?;
    key.verify(bytes, &signature, false)
        .map_err(|_| UpdateError::Signature("it does not match the release".into()))
}

/// The lowercase hex SHA-256 of `bytes`.
fn sha256_hex(bytes: &[u8]) -> String {
    use std::fmt::Write;
    Sha256::digest(bytes)
        .iter()
        .fold(String::with_capacity(64), |mut s, b| {
            let _ = write!(s, "{b:02x}");
            s
        })
}

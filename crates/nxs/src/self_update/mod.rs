//! `nxs self-update` (NXS-355): v1's self-updater, carried into v2 with the two channels NXS-350
//! decided. It asks the release origin's `/updater` whether a newer build is on the install's
//! channel, and unless only asked to check, downloads it, verifies it, and swaps the installed
//! `nxs` for it.
//!
//! - **Channels.** `beta` and `stable`, nothing else ([`Channel`]): an alpha is a GitHub
//!   prerelease with no update channel, so the updater never offers one, and a version with an
//!   alpha suffix is never taken even if a server offered it ([`version`]).
//! - **The stored channel.** An explicit `--channel` is stored for the install and reused by every
//!   later run; without one, the install is on `stable`. The store is v1's
//!   `~/.config/nxf/config.toml`, so an install that chose `beta` under v1 keeps it ([`config`]).
//! - **Fail-closed.** The download must match the `/updater` digest and carry a minisign signature
//!   by the key compiled into the binary; a binary without a key refuses to update, and nothing is
//!   written before both checks pass ([`verify`]).

mod channel;
mod config;
mod install;
mod updater;
pub mod verify;
mod version;

pub use channel::{Channel, UnknownChannel, CHANNELS};
pub use config::{config_dir, install_identity, InstallIdentity};
pub use updater::{base_url, Report, Updater, DEFAULT_BASE_URL};
pub use verify::{embedded_public_key, verify_artifact};

/// Why an update did not happen. Every variant is a refusal: none is read as "up to date".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateError {
    /// The download does not match the digest `/updater` gave.
    Sha256Mismatch { expected: String, actual: String },
    /// The minisign signature does not verify under the key compiled into the binary.
    Signature(String),
    /// The binary has no public key compiled in, so it cannot verify anything and refuses.
    NoKey,
    /// The verified release has no `nxs` to install.
    MissingBinary(String),
    /// `/updater` pointed the download at another origin than the one asked.
    UntrustedOrigin { url: String, expected: String },
    /// Reading or writing the disk failed.
    Io(String),
    /// Asking `/updater` or downloading failed.
    Http(String),
}

impl UpdateError {
    /// Whether the update was refused because the release could not be trusted, rather than
    /// because the disk or the network failed.
    pub fn is_verification(&self) -> bool {
        matches!(
            self,
            UpdateError::Sha256Mismatch { .. }
                | UpdateError::Signature(_)
                | UpdateError::NoKey
                | UpdateError::MissingBinary(_)
                | UpdateError::UntrustedOrigin { .. }
        )
    }
}

impl std::fmt::Display for UpdateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            UpdateError::Sha256Mismatch { expected, actual } => write!(
                f,
                "sha256 mismatch: expected {expected}, got {actual} (refusing to install)"
            ),
            UpdateError::Signature(e) => {
                write!(
                    f,
                    "signature verification failed: {e} (refusing to install)"
                )
            }
            UpdateError::NoKey => f.write_str(
                "this nxs binary is unsigned, a locally built or development build with no \
                 embedded minisign public key, so it cannot verify the update's signature and \
                 refuses to self-update. Install an official signed release instead: \
                 curl -fsSL https://nxsflow.com/nxs/install.sh | sh",
            ),
            UpdateError::MissingBinary(name) => {
                write!(f, "the release tarball does not contain a `{name}` binary")
            }
            UpdateError::UntrustedOrigin { url, expected } => write!(
                f,
                "refusing to download from an untrusted origin: {url} (expected origin {expected})"
            ),
            UpdateError::Io(e) | UpdateError::Http(e) => f.write_str(e),
        }
    }
}

impl std::error::Error for UpdateError {}

//! A session's sign-in to manufakt.io (RFC 0011, "Where the tokens live", "Refreshes are
//! serialized"; NXS-457): `sign-in.keys` in the session's folder, readable by the session's user
//! alone, holds the device code while it waits, then the refresh token and the access token with
//! its end. A container has no key store `nxs` can reach, and each `nxs` command is a process of
//! its own, so the file is the one place the sign-in lives. It is written to a temporary file,
//! synced to disk and renamed over the old one, so a reader never sees half of it.
//!
//! The broker rotates the refresh token on every refresh and revokes the whole chain when an old
//! one comes back, so [`SessionSignIn::access_token`] refreshes under an exclusive lock on
//! `sign-in.lock`: it reads the file again under the lock and uses its access token while that has
//! 60 seconds left, so one session refreshes at most once per access token, whatever runs in it.
//!
//! The file is JSON, one object whose `state` says which it holds:
//!
//! ```json
//! {"state":"waiting","stage":"staging","device_code":"…","expires_at":1797000600,"interval":5}
//! {"state":"signed_in","stage":"staging","refresh_token":"…","access_token":"…","access_expires_at":1797000300}
//! ```
//!
//! Times are seconds since the Unix epoch, by the session's clock.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};

use super::broker::{self, BrokerError};
use super::device_code::AGENT_CLIENT;
use super::tokens::CallError;
use super::Host;

/// How long before its end an access token is no longer used, in seconds.
const MARGIN: u64 = 60;

/// How long an access token lasts when the broker does not say, in seconds.
const ACCESS_LIFETIME: u64 = 300;

/// What `sign-in.keys` holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "state", rename_all = "snake_case")]
pub enum SignInFile {
    /// A device code that waits for the person.
    Waiting {
        stage: String,
        device_code: String,
        /// When the code ends.
        expires_at: u64,
        /// How long to wait between two polls, in seconds.
        interval: u64,
    },
    /// The tokens of a sign-in.
    SignedIn {
        stage: String,
        refresh_token: String,
        access_token: String,
        /// When the access token ends.
        access_expires_at: u64,
    },
}

impl SignInFile {
    /// The stage the file belongs to.
    pub fn stage(&self) -> &str {
        match self {
            SignInFile::Waiting { stage, .. } | SignInFile::SignedIn { stage, .. } => stage,
        }
    }
}

/// The sign-in file of one session, in its folder.
#[derive(Debug, Clone)]
pub struct SessionSignIn {
    folder: PathBuf,
}

impl SessionSignIn {
    /// The sign-in of the session whose folder is `folder`.
    pub fn in_folder(folder: &Path) -> SessionSignIn {
        SessionSignIn {
            folder: folder.to_path_buf(),
        }
    }

    /// `sign-in.keys`.
    pub fn keys(&self) -> PathBuf {
        self.folder.join("sign-in.keys")
    }

    /// `sign-in.lock`, empty.
    pub fn lock(&self) -> PathBuf {
        self.folder.join("sign-in.lock")
    }

    /// What the file holds; `None` when there is none.
    pub fn read(&self) -> io::Result<Option<SignInFile>> {
        let text = match fs::read_to_string(self.keys()) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(e),
        };
        serde_json::from_str(&text)
            .map(Some)
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    /// Writes `file` over the sign-in under the lock, readable by the session's user alone.
    pub fn write(&self, file: &SignInFile) -> io::Result<()> {
        let lock = locked_file(&self.lock())?;
        lock.lock()?;
        self.store(file)
    }

    /// Writes `file` over the sign-in through a temporary file that is synced to disk and renamed
    /// over it; the caller holds the lock.
    fn store(&self, file: &SignInFile) -> io::Result<()> {
        let temporary = self.folder.join("sign-in.keys.tmp");
        let _ = fs::remove_file(&temporary);
        let mut out = private(&temporary)?;
        out.write_all(serde_json::to_string(file)?.as_bytes())?;
        out.sync_all()?;
        drop(out);
        fs::rename(&temporary, self.keys())
    }

    /// Removes the sign-in file and its lock; a missing one is no error.
    pub fn remove(&self) -> io::Result<()> {
        for file in [self.keys(), self.lock()] {
            match fs::remove_file(&file) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e),
                _ => {}
            }
        }
        Ok(())
    }

    /// An access token with at least 60 seconds left, refreshed under the lock when the one in
    /// the file has less. A session without a sign-in, or one the broker refuses to refresh,
    /// must sign in again.
    pub fn access_token(&self, host: &dyn Host) -> Result<String, CallError> {
        self.token(host, None, None)
    }

    /// [`SessionSignIn::access_token`] of the sign-in to `stage`: a session signed in to another
    /// stage must sign in again, and gets no token (RFC 0011, "Reaching manufakt.io's relay").
    pub fn access_token_of(&self, host: &dyn Host, stage: &str) -> Result<String, CallError> {
        self.token(host, Some(stage), None)
    }

    /// An access token of the sign-in to `stage` other than `rejected`, which the backend
    /// answered with 401: refreshed under the lock, unless another process refreshed since and the
    /// file holds a newer token with 60 seconds left, so one session still refreshes once.
    pub fn refreshed(
        &self,
        host: &dyn Host,
        stage: &str,
        rejected: &str,
    ) -> Result<String, CallError> {
        self.token(host, Some(stage), Some(rejected))
    }

    fn token(
        &self,
        host: &dyn Host,
        of: Option<&str>,
        rejected: Option<&str>,
    ) -> Result<String, CallError> {
        let io = |e: io::Error| CallError::Unavailable(format!("the session's sign-in file: {e}"));
        let lock = locked_file(&self.lock()).map_err(io)?;
        lock.lock().map_err(io)?;
        let required = || {
            CallError::SignInRequired(
                "this session is not signed in to manufakt.io: run nxs sign-in --device".to_owned(),
            )
        };
        let Some(SignInFile::SignedIn {
            stage,
            refresh_token,
            access_token,
            access_expires_at,
        }) = self.read().map_err(io)?
        else {
            return Err(required());
        };
        if let Some(of) = of.filter(|of| *of != stage) {
            return Err(CallError::SignInRequired(format!(
                "this session is signed in to manufakt.io's {stage} stage, not its {of} stage: run nxs sign-in --device"
            )));
        }
        let now = seconds(host.now());
        if access_expires_at >= now + MARGIN && rejected != Some(access_token.as_str()) {
            return Ok(access_token);
        }
        let stage = host.stage(&stage).ok_or_else(required)?;
        let endpoints =
            broker::discover(&stage).map_err(|e| CallError::Unavailable(e.to_string()))?;
        let tokens =
            broker::refresh_as(&stage, &endpoints, AGENT_CLIENT, &refresh_token).map_err(|e| {
                match e {
                    BrokerError::Refused(why) => {
                        CallError::SignInRequired(format!("the broker refused the sign-in ({why})"))
                    }
                    other => CallError::Unavailable(other.to_string()),
                }
            })?;
        let renewed = SignInFile::SignedIn {
            stage: stage.name,
            refresh_token: tokens.refresh_token.unwrap_or(refresh_token),
            access_token: tokens.access_token.clone(),
            access_expires_at: now + tokens.expires_in.unwrap_or(ACCESS_LIFETIME),
        };
        self.store(&renewed).map_err(io)?;
        drop(lock);
        Ok(tokens.access_token)
    }
}

/// The lock file at `path`, created empty when it is missing.
fn locked_file(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(path)
}

/// A new file at `path`, readable and writable by its owner alone.
fn private(path: &Path) -> io::Result<File> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    options.open(path)
}

/// `time` in seconds since the Unix epoch.
pub fn seconds(time: SystemTime) -> u64 {
    time.duration_since(UNIX_EPOCH)
        .unwrap_or(Duration::ZERO)
        .as_secs()
}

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
//! {"state":"waiting","stage":"staging","device_code":"…","expires_at":1797000600,"interval":5,"dpop_jkt":"…"}
//! {"state":"signed_in","stage":"staging","refresh_token":"…","access_token":"…","access_expires_at":1797000300,"dpop_jkt":"…","confirmed_at":1797000000}
//! ```
//!
//! Times are seconds since the Unix epoch, by the session's clock.
//!
//! A sign-in is bound to a key of the session (RFC 0012, "Long-running sessions"; NXS-539):
//! `sign-in.key` beside the file holds its private key ([`DpopKey`]), and `dpop_jkt` names the
//! key's thumbprint, so every poll and refresh carries a DPoP proof of that key. A key that is
//! missing, unreadable or another means the session must sign in again; it never refreshes
//! without the proof. A file without `dpop_jkt` was written before sign-ins were bound, and its
//! refresh carries no proof until its grant ends. A bound grant lasts 7 days after the
//! confirmation or the last refresh, and 30 days after the confirmation at most, and each
//! refresh writes its new end into the session's `member.toml` as `signed_in_until`.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use nexus_flow_facade::DeviceSettings;
use serde::{Deserialize, Serialize};

use super::broker::{self, BrokerError};
use super::device_code::AGENT_CLIENT;
use super::dpop::DpopKey;
use super::tokens::CallError;
use super::Host;

/// How long before its end an access token is no longer used, in seconds.
const MARGIN: u64 = 60;

/// How long an access token lasts when the broker does not say, in seconds.
const ACCESS_LIFETIME: u64 = 300;

/// How long a sign-in lasts after its confirmation or its last refresh, in seconds: 7 days.
pub const IDLE: u64 = 7 * 24 * 60 * 60;

/// How long a bound sign-in lasts after its confirmation at most, in seconds: 30 days.
pub const ABSOLUTE: u64 = 30 * 24 * 60 * 60;

/// When a bound sign-in confirmed at `confirmed_at` ends once it was refreshed at `now`.
pub fn bound_until(confirmed_at: u64, now: u64) -> u64 {
    (now + IDLE).min(confirmed_at + ABSOLUTE)
}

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
        /// The thumbprint of the key in `sign-in.key`; `None` for a code asked for before
        /// sign-ins were bound.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dpop_jkt: Option<String>,
        /// The grant of pm's the code was asked under, for a role session (RFC 0011, "Role
        /// sessions sign in on pm's grant"); `None` for a code the person confirms.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pm_grant: Option<String>,
    },
    /// The tokens of a sign-in.
    SignedIn {
        stage: String,
        refresh_token: String,
        access_token: String,
        /// When the access token ends.
        access_expires_at: u64,
        /// The thumbprint of the key the refresh token is bound to; `None` for a sign-in made
        /// before sign-ins were bound.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dpop_jkt: Option<String>,
        /// When the person confirmed the sign-in; `None` before sign-ins were bound.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        confirmed_at: Option<u64>,
        /// The grant of pm's the sign-in came from, which ends it when it ends; `None` for a
        /// sign-in the person confirmed.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        pm_grant: Option<String>,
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

    /// The session's folder.
    pub(super) fn folder(&self) -> &Path {
        &self.folder
    }

    /// `sign-in.keys`.
    pub fn keys(&self) -> PathBuf {
        self.folder.join("sign-in.keys")
    }

    /// `sign-in.lock`, empty.
    pub fn lock(&self) -> PathBuf {
        self.folder.join("sign-in.lock")
    }

    /// `sign-in.key`, the private key the sign-in is bound to.
    pub fn key(&self) -> PathBuf {
        self.folder.join("sign-in.key")
    }

    /// The key whose thumbprint is `jkt`, from `sign-in.key`; why not, when the file is missing,
    /// unreadable or holds another key, for the caller to add the command that signs in again.
    pub fn bound_key(&self, jkt: &str) -> Result<DpopKey, String> {
        let text = fs::read_to_string(self.key())
            .map_err(|e| format!("the session's key sign-in.key cannot be read ({e})"))?;
        let key = DpopKey::from_text(&text)
            .map_err(|e| format!("the session's key sign-in.key is no key ({e})"))?;
        if key.thumbprint() != jkt {
            return Err(
                "the session's key sign-in.key is not the key its sign-in is bound to".to_owned(),
            );
        }
        Ok(key)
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

    /// Writes `key` over `sign-in.key` and then `file` over the sign-in, under the lock, both
    /// readable by the session's user alone.
    pub fn write_with_key(&self, file: &SignInFile, key: &DpopKey) -> io::Result<()> {
        let lock = locked_file(&self.lock())?;
        lock.lock()?;
        self.replace(&self.key(), &key.to_text())?;
        self.store(file)
    }

    /// Writes `file` over the sign-in; the caller holds the lock.
    fn store(&self, file: &SignInFile) -> io::Result<()> {
        self.replace(&self.keys(), &serde_json::to_string(file)?)
    }

    /// Writes `text` over `path` through a temporary file that is synced to disk and renamed
    /// over it, so a reader never sees half of it.
    pub(super) fn replace(&self, path: &Path, text: &str) -> io::Result<()> {
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(".tmp");
        let temporary = self.folder.join(name);
        let _ = fs::remove_file(&temporary);
        let mut out = private(&temporary)?;
        out.write_all(text.as_bytes())?;
        out.sync_all()?;
        drop(out);
        fs::rename(&temporary, path)
    }

    /// Removes the sign-in file, its key and its lock; a missing one is no error.
    pub fn remove(&self) -> io::Result<()> {
        for file in [self.keys(), self.key(), self.lock()] {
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
            dpop_jkt,
            confirmed_at,
            pm_grant,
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
        let key = match &dpop_jkt {
            Some(jkt) => Some(self.bound_key(jkt).map_err(|why| {
                CallError::SignInRequired(format!("{why}: run nxs sign-in --device"))
            })?),
            None => None,
        };
        let stage = host.stage(&stage).ok_or_else(required)?;
        let endpoints =
            broker::discover(&stage).map_err(|e| CallError::Unavailable(e.to_string()))?;
        let proof = key
            .map(|key| key.proof("POST", &endpoints.token_endpoint, now))
            .transpose()
            .map_err(|e| {
                CallError::SignInRequired(format!("the session's key sign-in.key: {e}"))
            })?;
        let tokens = broker::refresh_as(
            &stage,
            &endpoints,
            AGENT_CLIENT,
            &refresh_token,
            proof.as_deref(),
        )
        .map_err(|e| match (e, &pm_grant) {
            (BrokerError::Refused(why), Some(grant)) => CallError::SignInRequired(format!(
                "the broker refused the sign-in ({why}), which came from pm's grant: after 12 hours without a refresh, run nxs sign-in --device --grant {grant} again; once pm's grant ended, ask pm for its new grant id (nxs sign-in --grant) and run nxs sign-in --device --grant <id>; pm confirms either"
            )),
            (BrokerError::Refused(why), None) => {
                CallError::SignInRequired(format!("the broker refused the sign-in ({why})"))
            }
            (other, _) => CallError::Unavailable(other.to_string()),
        })?;
        let bound = dpop_jkt.is_some();
        let renewed = SignInFile::SignedIn {
            stage: stage.name.clone(),
            refresh_token: tokens.refresh_token.unwrap_or(refresh_token),
            access_token: tokens.access_token.clone(),
            access_expires_at: now + tokens.expires_in.unwrap_or(ACCESS_LIFETIME),
            dpop_jkt,
            confirmed_at,
            pm_grant,
        };
        self.store(&renewed).map_err(io)?;
        if let (true, Some(confirmed_at)) = (bound, confirmed_at) {
            self.record_until(&stage.name, bound_until(confirmed_at, now));
        }
        drop(lock);
        Ok(tokens.access_token)
    }

    /// Writes `until` as `signed_in_until` into the session's `member.toml`, while its
    /// `[manufaktio]` table names `stage`. The end is `nxs`'s estimate, so a file that cannot be
    /// written keeps the earlier one, and the refresh still counts.
    fn record_until(&self, stage: &str, until: u64) {
        let file = self.folder.join("member.toml");
        let Ok(mut settings) = DeviceSettings::read_file(&file) else {
            return;
        };
        match &mut settings.manufaktio {
            Some(m) if m.stage == stage && m.signed_in_until != Some(until) => {
                m.signed_in_until = Some(until);
            }
            _ => return,
        }
        let _ = settings.write_file(&file);
    }
}

/// The lock file at `path`, created empty when it is missing.
pub(super) fn locked_file(path: &Path) -> io::Result<File> {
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

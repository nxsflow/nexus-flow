//! A member's own settings (RFC 0001, "Sync", **One relay per member database.**): the relay the
//! member's database syncs through, and when `nxs sync` last found nothing behind or unconfirmed.
//! The device's member keeps them in `device.toml` in the data directory, and a session's member
//! in `member.toml` in its session's folder (NXS-230), never in `nexus-flow.toml`: which relay a
//! machine syncs through is the machine's choice, and a URL may carry a host a team keeps private.
//!
//! ```toml
//! relay = "wss://relay.example.org"   # optional: without it the database is in island mode
//! synced_at = 1795000000              # optional: seconds since the Unix epoch
//!
//! [manufaktio]                        # only on a member signed in to manufakt.io; without a
//! stage = "prod"                      # relay above, it syncs through the stage's (RFC 0001)
//! sign_in = "required"                # optional: what the last renewal of its relay token found
//! signed_in_until = 1795043200        # a session's only: when its sign-in ends (RFC 0011)
//! ```
//!
//! The SDK reports no time of the last sync, so nxs records `synced_at` itself (NEX-102). Its
//! relay function records `sign_in` after each renewal, so `nxs sync --status` reports it without
//! the network ("When the sign-in lapses"; NXS-403). A session that signs in with a device code
//! records when its sign-in ends, 12 hours after the person confirmed it by the session's clock,
//! in seconds since the Unix epoch, as `synced_at` is (RFC 0011, "The 12-hour cap"; NXS-457).

use std::fmt;
use std::fs;
use std::io;
use std::path::{Path, PathBuf};
use std::str::FromStr;

use toml::{Table, Value};

use crate::data_dir::DataDir;

/// A relay's URL: `ws://` or `wss://` and a host, the only URLs NoCentralDB opens (NoCentralDB
/// RFC 0009, "The relay connection").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RelayUrl(String);

impl RelayUrl {
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for RelayUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Text that is not a relay's URL.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NotARelayUrl(pub String);

impl fmt::Display for NotARelayUrl {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "{:?} is not a relay URL: it must start with ws:// or wss:// and name a host",
            self.0
        )
    }
}

impl std::error::Error for NotARelayUrl {}

impl FromStr for RelayUrl {
    type Err = NotARelayUrl;

    fn from_str(text: &str) -> Result<Self, Self::Err> {
        let rest = text
            .strip_prefix("wss://")
            .or_else(|| text.strip_prefix("ws://"));
        match rest {
            Some(rest) if !rest.is_empty() && !rest.starts_with('/') => {
                Ok(RelayUrl(text.to_owned()))
            }
            _ => Err(NotARelayUrl(text.to_owned())),
        }
    }
}

/// Why a member's settings file could not be read or written.
#[derive(Debug)]
pub struct SettingsError {
    pub file: PathBuf,
    pub problem: String,
}

impl fmt::Display for SettingsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.file.display(), self.problem)
    }
}

impl std::error::Error for SettingsError {}

/// What the last renewal of a manufakt.io relay token found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SignIn {
    /// The sign-in holds: the last renewal got a token, or none failed since signing in.
    SignedIn,
    /// The device is not signed in, or the broker or the backend refused its sign-in: the person
    /// must run `nxs sign-in` again.
    Required,
}

impl SignIn {
    /// The state as `device.toml` and `nxs sync --status` write it.
    pub fn as_str(self) -> &'static str {
        match self {
            SignIn::SignedIn => "signed_in",
            SignIn::Required => "required",
        }
    }
}

/// How the member's last call of manufakt.io's `relayApi.admission` ended (NXS-502).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AdmissionOutcome {
    /// The backend gave an admission.
    Issued,
    /// The backend answered with an error status.
    Refused,
    /// The backend could not be reached, or its answer held no admission.
    Unavailable,
}

impl AdmissionOutcome {
    /// The outcome as the settings and `nxs sync --status` write it.
    pub fn as_str(self) -> &'static str {
        match self {
            AdmissionOutcome::Issued => "issued",
            AdmissionOutcome::Refused => "refused",
            AdmissionOutcome::Unavailable => "unavailable",
        }
    }
}

/// The member's last call of manufakt.io's `relayApi.admission`: how it ended, and for a refusal
/// the backend's HTTP status and error name; never the identity it asked for or the admission's
/// text (NXS-502).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Admission {
    pub outcome: AdmissionOutcome,
    /// The backend's HTTP status, for a refusal.
    pub status: Option<u16>,
    /// The backend's error name, such as `RelayAdmissionOtherIdentity`, for a refusal.
    pub error: Option<String>,
}

/// A member's sign-in to manufakt.io, in the `[manufaktio]` table of `device.toml` or of a
/// session's `member.toml`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Manufaktio {
    /// The stage it signed in to, such as `prod` or `staging`.
    pub stage: String,
    /// What the last renewal found; `None` until one ran.
    pub sign_in: Option<SignIn>,
    /// When a session's sign-in ends, in seconds since the Unix epoch: `nxs`'s estimate, 12
    /// hours after the person confirmed it. `None` on a device.
    pub signed_in_until: Option<u64>,
    /// The member's last call of `relayApi.admission`; `None` until one ran.
    pub admission: Option<Admission>,
}

/// A member's settings: the device's from `device.toml`, a session's from its `member.toml`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DeviceSettings {
    /// The relay the database syncs through; `None` in island mode.
    pub relay: Option<RelayUrl>,
    /// When `nxs sync` last found nothing behind or unconfirmed, in seconds since the Unix
    /// epoch; `None` until it first did.
    pub synced_at: Option<u64>,
    /// The device's sign-in to manufakt.io; `None` on a member that is not signed in there.
    pub manufaktio: Option<Manufaktio>,
}

impl DeviceSettings {
    /// What `nxs sync --status` reports as `sign_in`: `None` on a member that does not sync
    /// through manufakt.io's relay, because it is not signed in there or a device set a relay of
    /// its own, otherwise what the last renewal recorded, `signed_in` until one failed. A session's
    /// relay is the stage's while its `[manufaktio]` table is there: a relay set elsewhere removes
    /// the table (RFC 0011, "Reaching manufakt.io's relay").
    pub fn sign_in(&self) -> Option<SignIn> {
        let manufaktio = self.manufaktio.as_ref()?;
        if self.relay.is_some() && manufaktio.signed_in_until.is_none() {
            return None;
        }
        Some(manufaktio.sign_in.unwrap_or(SignIn::SignedIn))
    }

    /// When the member's sign-in to manufakt.io ends, as a session records it; `None` on a device
    /// and on a member that is not signed in.
    pub fn signed_in_until(&self) -> Option<u64> {
        self.manufaktio.as_ref().and_then(|m| m.signed_in_until)
    }

    /// What `nxs sync --status` reports as `admission`: the member's last call of
    /// `relayApi.admission`, while it syncs through manufakt.io's relay, as for [`Self::sign_in`].
    pub fn admission(&self) -> Option<Admission> {
        self.sign_in()?;
        self.manufaktio.as_ref()?.admission.clone()
    }

    /// Reads the device's settings in `data`; a missing file holds none.
    pub fn read(data: &DataDir) -> Result<Self, SettingsError> {
        Self::read_file(&data.settings())
    }

    /// Reads the settings in `file`; a missing file holds none.
    pub fn read_file(file: &Path) -> Result<Self, SettingsError> {
        let fail = |problem: String| SettingsError {
            file: file.to_path_buf(),
            problem,
        };
        let text = match fs::read_to_string(file) {
            Ok(text) => text,
            Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Self::default()),
            Err(e) => return Err(fail(e.to_string())),
        };
        let table: Table = text
            .parse()
            .map_err(|e: toml::de::Error| fail(format!("not valid TOML: {}", e.message())))?;
        let mut settings = Self::default();
        for (key, value) in table {
            match (key.as_str(), value) {
                ("relay", Value::String(url)) => {
                    settings.relay =
                        Some(url.parse().map_err(|e: NotARelayUrl| fail(e.to_string()))?)
                }
                ("synced_at", Value::Integer(seconds)) if seconds >= 0 => {
                    settings.synced_at = Some(seconds as u64)
                }
                ("manufaktio", Value::Table(table)) => {
                    settings.manufaktio = Some(manufaktio(table).map_err(fail)?)
                }
                ("relay", _) => return Err(fail("relay must be a string".to_owned())),
                ("synced_at", _) => {
                    return Err(fail(
                        "synced_at must be a whole number of seconds".to_owned(),
                    ))
                }
                (other, _) => return Err(fail(format!("{other} is not a key nxs knows"))),
            }
        }
        Ok(settings)
    }

    /// Writes the settings as the device's into `data`, creating the directory if needed.
    pub fn write(&self, data: &DataDir) -> Result<(), SettingsError> {
        let file = data.settings();
        data.open().map_err(|e| SettingsError {
            file: file.clone(),
            problem: e.to_string(),
        })?;
        self.write_file(&file)
    }

    /// Writes the settings into `file`, whose folder must exist.
    pub fn write_file(&self, file: &Path) -> Result<(), SettingsError> {
        let fail = |e: io::Error| SettingsError {
            file: file.to_path_buf(),
            problem: e.to_string(),
        };
        let mut table = Table::new();
        if let Some(relay) = &self.relay {
            table.insert("relay".to_owned(), Value::String(relay.0.clone()));
        }
        if let Some(seconds) = self.synced_at {
            let seconds = i64::try_from(seconds).unwrap_or(i64::MAX);
            table.insert("synced_at".to_owned(), Value::Integer(seconds));
        }
        if let Some(manufaktio) = &self.manufaktio {
            let mut inner = Table::new();
            inner.insert("stage".to_owned(), Value::String(manufaktio.stage.clone()));
            if let Some(sign_in) = manufaktio.sign_in {
                inner.insert(
                    "sign_in".to_owned(),
                    Value::String(sign_in.as_str().to_owned()),
                );
            }
            if let Some(until) = manufaktio.signed_in_until {
                let until = i64::try_from(until).unwrap_or(i64::MAX);
                inner.insert("signed_in_until".to_owned(), Value::Integer(until));
            }
            if let Some(admission) = &manufaktio.admission {
                inner.insert(
                    "admission".to_owned(),
                    Value::String(admission.outcome.as_str().to_owned()),
                );
                if let Some(status) = admission.status {
                    inner.insert("admission_status".to_owned(), Value::Integer(status.into()));
                }
                if let Some(error) = &admission.error {
                    inner.insert("admission_error".to_owned(), Value::String(error.clone()));
                }
            }
            table.insert("manufaktio".to_owned(), Value::Table(inner));
        }
        fs::write(file, table.to_string()).map_err(fail)
    }
}

/// The `[manufaktio]` table, or what is wrong with it.
fn manufaktio(table: Table) -> Result<Manufaktio, String> {
    let mut stage = None;
    let mut sign_in = None;
    let mut signed_in_until = None;
    let mut outcome = None;
    let mut status = None;
    let mut error = None;
    for (key, value) in table {
        match (key.as_str(), value) {
            ("stage", Value::String(name)) => stage = Some(name),
            ("sign_in", Value::String(state)) => {
                sign_in = Some(match state.as_str() {
                    "signed_in" => SignIn::SignedIn,
                    "required" => SignIn::Required,
                    _ => return Err("manufaktio.sign_in must be signed_in or required".to_owned()),
                })
            }
            ("signed_in_until", Value::Integer(seconds)) if seconds >= 0 => {
                signed_in_until = Some(seconds as u64)
            }
            ("admission", Value::String(state)) => {
                outcome = Some(match state.as_str() {
                    "issued" => AdmissionOutcome::Issued,
                    "refused" => AdmissionOutcome::Refused,
                    "unavailable" => AdmissionOutcome::Unavailable,
                    _ => {
                        return Err(
                            "manufaktio.admission must be issued, refused or unavailable"
                                .to_owned(),
                        )
                    }
                })
            }
            ("admission_status", Value::Integer(code)) => {
                status =
                    Some(u16::try_from(code).map_err(|_| {
                        "manufaktio.admission_status must be an HTTP status".to_owned()
                    })?)
            }
            ("admission_error", Value::String(name)) => error = Some(name),
            ("admission" | "admission_status" | "admission_error", _) => {
                return Err(format!("manufaktio.{key} has the wrong type"))
            }
            ("signed_in_until", _) => {
                return Err(
                    "manufaktio.signed_in_until must be a whole number of seconds".to_owned(),
                )
            }
            (other, _) => return Err(format!("manufaktio.{other} is not a key nxs knows")),
        }
    }
    let stage = stage.ok_or("manufaktio.stage must be a string")?;
    let admission = outcome.map(|outcome| Admission {
        outcome,
        status,
        error,
    });
    Ok(Manufaktio {
        stage,
        sign_in,
        signed_in_until,
        admission,
    })
}

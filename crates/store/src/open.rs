//! Opening the device member's database (RFC 0001, "The local data on disk", "Reading and
//! writing"): once the repository's root is found, the data directory is checked to lie outside
//! it, and only then is anything created. The database lives under `device/` in the data
//! directory and opens from the committed model lock.
//!
//! The device's database syncs, while it is open, through the relay the device's settings name,
//! and works in island mode without one (RFC 0001, "Sync"). Opening never waits for sync; a
//! caller that must not touch the network, such as `nxs sync --status`, opens it
//! [`Network::Offline`]. A session's member syncs through the relay its own settings name, in its
//! session's folder, never through the device's (NXS-230).

use std::fmt;
use std::io;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nocentraldb::{Db, ErrorCode, OpenOptions};

use crate::config::ConfigError;
use crate::data_dir::DataDir;
use crate::device::{DeviceSettings, RelayUrl, SettingsError};
use crate::id::{NotASpaceId, SessionId};
use crate::member_select::{RunAs, SessionFiles};
use crate::model;
use crate::repo_root::{RepoRoot, RootError};
use crate::token_relay::TokenRelay;

/// Where the device member's keys live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DeviceKeys {
    /// The platform's key store: the Keychain, the Credential Manager or the Secret Service
    /// (RFC 0001, "Members").
    KeyStore,
    /// A file, for a machine with no key store. Only the file's permissions protect it.
    File(PathBuf),
}

impl DeviceKeys {
    /// The keys of the device database at `database`. The key store keeps each database's keys
    /// under its own path already; a key file holds one database's keys, so a database beside
    /// `device/`, `device-<n>/`, keeps its own in the file named with `-<n>` after its stem
    /// (`device.keys` becomes `device-2.keys`), and never reads the keys of the account it left.
    pub(crate) fn of(&self, database: &Path) -> DeviceKeys {
        let DeviceKeys::File(file) = self else {
            return self.clone();
        };
        let beside = database
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(|name| name.strip_prefix("device"))
            .filter(|n| !n.is_empty());
        let (Some(n), Some(stem)) = (beside, file.file_stem().and_then(|s| s.to_str())) else {
            return self.clone();
        };
        let name = match file.extension().and_then(|e| e.to_str()) {
            Some(ext) => format!("{stem}{n}.{ext}"),
            None => format!("{stem}{n}"),
        };
        DeviceKeys::File(file.with_file_name(name))
    }
}

/// What to do about a macOS keychain that holds an item of nxs but refuses it to this build
/// (NXS-525): the same advice for the device's keys and the sign-in's refresh token (NXS-576).
pub const KEYCHAIN_ADVICE: &str = "allow nxs to use the item in Keychain Access, or run a signed \
     release of nxs, which keeps opening the items an earlier signed release stored";

/// Why the device's database could not be opened, or the space not created.
#[derive(Debug)]
pub enum InitError {
    /// The root could not be found, or the data directory lies inside it.
    Root(RootError),
    /// `nexus-flow.toml` could not be read or written.
    Config(ConfigError),
    /// The data directory could not be created.
    DataDir { path: PathBuf, error: io::Error },
    /// A space id in `nexus-flow.toml` is not one.
    SpaceId { file: PathBuf, error: NotASpaceId },
    /// The device's keys live in the platform's key store, and this machine has none that can
    /// be reached (NEX-224). Its message names the key store's own `reason` first (NXS-499), then,
    /// as a hint, what to do about a keychain that refuses an item another build stored, which can
    /// look the same on a Mac (NXS-576), and how a cloud session joins instead (NXS-288).
    KeyStoreUnavailable {
        /// Why the key store could not be reached, as NoCentralDB words it, such as "no platform
        /// keystore is reachable (access was refused)", without its advice to name a key file,
        /// which a device does not take.
        reason: String,
    },
    /// The macOS keychain holds the device's keys but refuses them to this build (NXS-525). Its
    /// message names the keychain item and what to do: allow nxs access to it in Keychain Access,
    /// or run a signed build.
    KeyStoreAccessDenied {
        /// Why the keychain refused, as NoCentralDB words it, naming the item, without the SDK's
        /// advice to open the database at a new path, which a device does not take.
        reason: String,
    },
    /// The device's settings in the data directory could not be read.
    Settings(SettingsError),
    /// NoCentralDB refused to open the database or to create the space.
    Database { message: String },
    /// The database's storage could not be used, for `reason` (NXS-522); `message` is what
    /// NoCentralDB said.
    Storage {
        reason: StorageReason,
        message: String,
    },
    /// The session a command runs as is not running: its folder holds no database and keys.
    NoSession { session: SessionId, folder: PathBuf },
    /// A database that created or recovered its account was asked to open for pairing
    /// (NXS-579): it is reopened with the opener that made it, since opened for pairing it would
    /// create no account space when it first pairs another device. Nothing was changed.
    NotForPairing,
    /// `nexus-flow.toml` names the copy `space`, whose merge into the account's space `into` did
    /// not complete (RFC 0012, "Nothing is lost if it stops"): `nxs sync` carries it on first.
    MergeUnfinished { space: String, into: String },
    /// Another process that writes the database at `path` held its lock for all of `waited`
    /// (NXS-668, `crate::database_lock`): nothing was opened.
    Busy { path: PathBuf, waited: Duration },
}

/// Why a database's storage could not be used (NXS-522), from NoCentralDB's error code.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StorageReason {
    /// The browser offers no OPFS, as a private window of Firefox or Safari: nothing was opened
    /// and nothing created (`StorageUnavailable`).
    Unavailable,
    /// The storage failed. In a browser that is most often another tab of the origin holding the
    /// database: the SDK opens a browser database in one tab at a time (`StorageFailed`).
    Failed,
    /// The browser dropped the database's files while it kept its keys: nothing opens, and the
    /// device is paired again under a new database (`StorageLost`).
    Lost,
}

/// The storage reason of NoCentralDB's error code `code`; `None` for a code that is no storage
/// failure.
pub fn storage_reason(code: ErrorCode) -> Option<StorageReason> {
    match code {
        ErrorCode::StorageUnavailable => Some(StorageReason::Unavailable),
        ErrorCode::StorageFailed => Some(StorageReason::Failed),
        ErrorCode::StorageLost => Some(StorageReason::Lost),
        _ => None,
    }
}

/// Whether an open database may reach the relay.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Network {
    /// It syncs through the relay the member's own settings name, if any.
    Relay,
    /// It stays off the network, whatever the settings name.
    Offline,
}

impl fmt::Display for InitError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            InitError::Root(e) => e.fmt(f),
            InitError::Config(e) => e.fmt(f),
            InitError::DataDir { path, error } => write!(
                f,
                "cannot create the data directory {}: {error}",
                path.display()
            ),
            InitError::SpaceId { file, error } => write!(f, "{}: {error}", file.display()),
            InitError::KeyStoreUnavailable { reason } => write!(
                f,
                "{reason}, and nxs keeps the device's keys only in the platform's key store. \
                 Hint: where the key store is there but refuses an item another build of nxs stored, \
                 as the macOS keychain can, {KEYCHAIN_ADVICE}; \
                 a container, such as a cloud session, has no key store and does not run nxs init: \
                 run nxs init on your own device; in the session, run nxs session start --role pm --pairing; \
                 on the device, nxs member pair <request>; in the session, nxs session complete-pairing <response>",
            ),
            InitError::KeyStoreAccessDenied { reason } => {
                write!(f, "{reason}. Hint: {KEYCHAIN_ADVICE}")
            }
            InitError::Settings(e) => e.fmt(f),
            InitError::Database { message } => {
                write!(f, "the device's database: {message}")
            }
            InitError::Storage { message, .. } => {
                write!(f, "the database's storage: {message}")
            }
            InitError::NoSession { session, folder } => write!(
                f,
                "the session {session} is not running: {} holds no session database and keys; check NXS_SESSION or start the session with nxs session start",
                folder.display()
            ),
            InitError::NotForPairing => f.write_str(
                "this database created or recovered its account, so it is not opened for pairing: reopen it with the opener that made it",
            ),
            InitError::MergeUnfinished { space, into } => write!(
                f,
                "nexus-flow.toml names the space {space}, whose merge into your account's space {into} did not complete: run nxs sync to carry it on"
            ),
            InitError::Busy { path, waited } => write!(
                f,
                "another nxs command that writes the database {} still runs after {}s: let it end and run this again",
                path.display(),
                waited.as_secs()
            ),
        }
    }
}

impl std::error::Error for InitError {}

impl From<RootError> for InitError {
    fn from(e: RootError) -> Self {
        InitError::Root(e)
    }
}

impl From<ConfigError> for InitError {
    fn from(e: ConfigError) -> Self {
        InitError::Config(e)
    }
}

impl From<SettingsError> for InitError {
    fn from(e: SettingsError) -> Self {
        InitError::Settings(e)
    }
}

impl From<nocentraldb::Error> for InitError {
    fn from(e: nocentraldb::Error) -> Self {
        open_error(e.code(), &e.to_string())
    }
}

/// The error of an open NoCentralDB refused with `code` and `message`.
pub fn open_error(code: ErrorCode, message: &str) -> InitError {
    match code {
        ErrorCode::KeyStoreUnavailable => InitError::KeyStoreUnavailable {
            reason: key_store_reason(message),
        },
        ErrorCode::KeyStoreAccessDenied => InitError::KeyStoreAccessDenied {
            reason: access_denied_reason(message),
        },
        code => match storage_reason(code) {
            Some(reason) => InitError::Storage {
                reason,
                message: message.to_owned(),
            },
            None => InitError::Database {
                message: message.to_owned(),
            },
        },
    }
}

/// The SDK's reason a key store could not be reached, without the advice it adds for an app that
/// can keep its keys in a file: nxs keeps a device's keys only in the key store (NXS-499).
fn key_store_reason(message: &str) -> String {
    match message.split_once("; name a key file") {
        Some((reason, _)) => reason.to_owned(),
        None => message.to_owned(),
    }
}

/// The SDK's reason a keychain refused this build, naming the item, without the advice it adds
/// for an app that can open its database at another path (NXS-525).
fn access_denied_reason(message: &str) -> String {
    match message.split_once(". Allow this build") {
        Some((reason, _)) => reason.to_owned(),
        None => message.to_owned(),
    }
}

/// Opens the database of the member `run_as` names, for the repository at `root`, with the relay
/// it syncs through. A data directory inside the root is refused before anything is created.
pub(crate) async fn open_in(
    root: &RepoRoot,
    data: &DataDir,
    run_as: RunAs,
    network: Network,
) -> Result<(Db, Option<RelayUrl>), InitError> {
    root.check_data_dir(data)?;
    open_member(data, run_as, network).await
}

/// Opens the device member's database in `data`, creating it on first open, syncing through
/// `relay` when one is given and in island mode otherwise.
pub(crate) async fn open_db(
    data: &DataDir,
    keys: DeviceKeys,
    relay: Option<&RelayUrl>,
) -> Result<Db, InitError> {
    open_device(data, keys, relay, None).await
}

/// [`open_db`], syncing through `token` instead of `relay` when it is given (RFC 0001, "Sync",
/// **A token-gated relay.**).
pub(crate) async fn open_device(
    data: &DataDir,
    keys: DeviceKeys,
    relay: Option<&RelayUrl>,
    token: Option<&TokenRelay>,
) -> Result<Db, InitError> {
    data.open().map_err(|error| InitError::DataDir {
        path: data.root().to_path_buf(),
        error,
    })?;
    let database = data.device();
    #[cfg(not(target_arch = "wasm32"))]
    crate::database_lock::before_open(&database)?;
    let options = match keys.of(&database) {
        DeviceKeys::KeyStore => OpenOptions::new(model::LOCK).path(database),
        DeviceKeys::File(file) => OpenOptions::new(model::LOCK).path(database).key_file(file),
    };
    let options = match (token, relay) {
        (Some(token), _) => token.options(options),
        (None, Some(relay)) => options.relay(relay.as_str()),
        (None, None) => options,
    };
    Ok(Db::open(options).await?)
}

/// Opens the device database at `database` in `data`, off the network: how the merge reads the
/// database a device left behind when it paired beside it (RFC 0012, "When a second copy of the
/// project merges"). It reads that database's own keys.
pub(crate) async fn open_device_at(keys: DeviceKeys, database: &Path) -> Result<Db, InitError> {
    if !database.exists() {
        return Err(InitError::Database {
            message: format!("{} does not exist", database.display()),
        });
    }
    let options = match keys.of(database) {
        DeviceKeys::KeyStore => OpenOptions::new(model::LOCK).path(database),
        DeviceKeys::File(file) => OpenOptions::new(model::LOCK).path(database).key_file(file),
    };
    Ok(Db::open(options).await?)
}

/// Opens the database of the member `run_as` names in `data`, with the relay it syncs through:
/// with [`Network::Relay`], the one the member's own settings name, the device's `device.toml`
/// or the session's `member.toml`; an offline open has none. A session that is not running is
/// refused before anything is created, the data directory included.
pub(crate) async fn open_member(
    data: &DataDir,
    run_as: RunAs,
    network: Network,
) -> Result<(Db, Option<RelayUrl>), InitError> {
    open_member_through(data, run_as, network, None).await
}

/// [`open_member`], syncing through `token` instead of the relay the member's settings name when
/// it is given.
pub(crate) async fn open_member_through(
    data: &DataDir,
    run_as: RunAs,
    network: Network,
    token: Option<&TokenRelay>,
) -> Result<(Db, Option<RelayUrl>), InitError> {
    match run_as {
        RunAs::Device(keys) => {
            let relay = match network {
                Network::Relay => DeviceSettings::read(data)?.relay,
                Network::Offline => None,
            };
            let db = open_device(data, keys, relay.as_ref(), token).await?;
            Ok((db, relay))
        }
        RunAs::Session(session) => {
            let files = SessionFiles::of(data, &session);
            if !files.running() {
                return Err(InitError::NoSession {
                    session,
                    folder: files.folder,
                });
            }
            let options = OpenOptions::new(model::LOCK);
            let options = if files.is_agent() {
                options.agent()
            } else {
                options.sub_agent()
            };
            let settings = match network {
                Network::Relay => DeviceSettings::read_file(&files.settings)?,
                Network::Offline => DeviceSettings::default(),
            };
            let relay = settings.relay;
            #[cfg(not(target_arch = "wasm32"))]
            crate::database_lock::before_open(&files.database)?;
            let options = options.path(files.database).key_file(files.keys);
            let options = match (token, &relay) {
                (Some(token), _) => token.options(options),
                (None, Some(_)) if settings.manufaktio.is_some() => options,
                (None, Some(relay)) => options.relay(relay.as_str()),
                (None, None) => options,
            };
            Ok((Db::open(options).await?, relay))
        }
    }
}

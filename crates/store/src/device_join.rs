//! A further device of a developer joins their account (RFC 0001, "Joining a further device";
//! NoCentralDB RFC 0010, "Adding a device or an agent to an account"), in three steps:
//!
//! 1. [`request`] on the new device opens its database for pairing (`OpenOptions::pairing()`)
//!    and returns its invitation, which holds its public keys and nothing secret. Asked again
//!    before the pairing completes, it returns the same invitation. A device whose database
//!    already belongs to an account is refused, and nothing changes: NoCentralDB would link its
//!    account instead, which RFC 0001 does not ask for.
//! 2. [`pair`] on a device of the account answers it with `account.pair` of kind `device`. The
//!    answer carries the account key sealed to the new device. NoCentralDB adds the new device,
//!    as admin, to every space where the pairing device is an admin, and the pairing device
//!    writes its `spaceMember` record there, with its own role (`crate::members::paired`).
//! 3. [`complete`] on the new device completes the pairing with that answer. The device then
//!    belongs to the account, and its invitation carries the account's certificate.
//!
//! Each step names the new device's member id: the new device's database knows it from the
//! start (`Db::member()`), and the pairing device reads it from the invitation
//! (`Invitation::member()`).

use std::fmt;
use std::path::Path;

use nocentraldb::{
    Db, Error as SdkError, ErrorCode, Invitation, OpenOptions, PairKind, PairingAnswer,
};

use crate::challenge::Closed;
use crate::data_dir::DataDir;
use crate::device::DeviceSettings;
use crate::members;
use crate::memory::CaughtUpError;
use crate::model;
use crate::open::{DeviceKeys, InitError};
use crate::opened::Opened;
use crate::pairing_confirmed::{self, Confirmation};
use crate::repo_root::RepoRoot;

#[cfg(not(target_arch = "wasm32"))]
mod words;
#[cfg(not(target_arch = "wasm32"))]
pub use words::{request_pairing, RelayRequest};

/// Where the device stands in joining an account.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JoinState {
    /// Its database waits to be paired.
    Waiting,
    /// It belongs to the account.
    Paired,
}

impl JoinState {
    /// The state as `nxs device` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            JoinState::Waiting => "waiting",
            JoinState::Paired => "paired",
        }
    }
}

/// What `nxs device join` returns on the new device.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Joining {
    /// The device's member id, 64 hex digits (`Db::member()`), the same before and after the
    /// pairing.
    pub member_id: String,
    /// The fingerprint of the account it belongs to; `None` while it waits to be paired.
    pub account_fingerprint: Option<String>,
    /// The identity of the account it belongs to, 64 lowercase hex digits, by which a relay's
    /// allowlist admits it (NoCentralDB RFC 0015); `None` while it waits to be paired.
    pub account_identity: Option<String>,
    pub state: JoinState,
    /// The device's invitation (`ncdb-invite-…`): without a certificate while it waits, with
    /// the account's once it is paired.
    pub invitation: String,
}

/// What `nxs device pair` returns on the device of the account.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DevicePaired {
    /// The new device's member id, as its invitation names it (`Invitation::member()`).
    pub member_id: String,
    /// The fingerprint of the account it was paired into.
    pub account_fingerprint: Option<String>,
    /// The identity of the account it was paired into, 64 lowercase hex digits.
    pub account_identity: Option<String>,
    pub state: JoinState,
    /// The answer (`ncdb-pair-1:…`) the new device completes its pairing with.
    pub answer: String,
    /// What of the pairing's changes the relay had not confirmed when it returned (NXS-686).
    pub confirmation: Confirmation,
}

/// Why a device could not join an account, or not be paired.
#[derive(Debug)]
pub enum DeviceJoinError {
    /// The repository, the data directory or the database could not be opened.
    Open(InitError),
    /// The device's database already belongs to an account, whose identity it names where it
    /// can be read: joining another account would leave it behind (RFC 0001, "Sync").
    InAccount { identity: Option<String> },
    /// The device has no database waiting to be paired: run `nxs device join --request` first.
    NotRequested,
    /// The text is not an invitation.
    NotAnInvitation { message: String },
    /// The answer is no pairing answer, or not one for this device; nothing changed, and the
    /// device still waits to be paired.
    Pairing { message: String },
    /// NoCentralDB does not let this member pair the invitation: it holds no account key, or
    /// the invitation's member already has an account or asks to be paired as an agent.
    NotAllowed { message: String },
    /// The device of the invitation no longer waits for an answer from this account through the
    /// relay (RFC 0012, "Leg 2: the pairing"): `reason` says why, as NoCentralDB gave it, and is
    /// `None` where the wait ended without NoCentralDB's word.
    Expired { reason: Option<Closed> },
    /// This device did not catch up on the account's spaces before it paired the device of the
    /// invitation (NXS-630), within [`crate::pairing_catch_up::CATCH_UP`]: nothing was paired,
    /// and the other device still waits.
    NotCaughtUp(CaughtUpError),
}

impl fmt::Display for DeviceJoinError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            DeviceJoinError::Open(e) => e.fmt(f),
            DeviceJoinError::InAccount { identity } => {
                let account = match identity {
                    Some(identity) => format!("an account of its own, {identity}"),
                    None => "an account of its own".to_owned(),
                };
                write!(
                    f,
                    "this device already holds {account}: joining another account leaves it behind: it would stay on this device untouched, with every space it holds and everything written there, but nxs would no longer open it; to pair beside it anyway, run nxs device join --request --leave-account"
                )
            }
            DeviceJoinError::NotRequested => {
                f.write_str("this device waits for no pairing: run nxs device join --request first")
            }
            DeviceJoinError::NotAnInvitation { message } => {
                write!(f, "not an invitation: {message}")
            }
            DeviceJoinError::Pairing { message } => write!(
                f,
                "the pairing was not completed, and the device still waits to be paired: {message}"
            ),
            DeviceJoinError::NotAllowed { message } => f.write_str(message),
            DeviceJoinError::Expired { reason } => write!(
                f,
                "the device to pair no longer waits for this account: {}; start the pairing again",
                reason.map_or("its wait lapsed or was withdrawn", Closed::clause)
            ),
            DeviceJoinError::NotCaughtUp(e) => f.write_str(&crate::pairing_catch_up::refusal(e)),
        }
    }
}

impl std::error::Error for DeviceJoinError {}

impl From<InitError> for DeviceJoinError {
    fn from(e: InitError) -> Self {
        DeviceJoinError::Open(e)
    }
}

/// Opens the new device's database for pairing, for the repository at or above `dir`, in the
/// data directory `data`, which must lie outside it, and returns its invitation. A database that
/// belongs to an account is refused before anything changes.
pub async fn request(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Joining, DeviceJoinError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let db = open_waiting(dir, data, &data.device(), keys, true).await?;
    Ok(waiting(&db).await)
}

/// [`request`], for a device that leaves the account it holds (`nxs device join --request
/// --leave-account`; RFC 0001, "Sync"): when the device's newest database belongs to an account,
/// a new one is opened for pairing beside it, in [`DataDir::device_beside`], and the old one stays
/// as it is, untouched; the last sync `device.toml` records goes with it. A device without an account, or one whose newest database already waits
/// to be paired, requests as [`request`] does.
pub async fn request_beside(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> Result<Joining, DeviceJoinError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    match request(dir, data, keys.clone()).await {
        Err(DeviceJoinError::InAccount { .. }) => {}
        other => return other,
    }
    let db = open_waiting(dir, data, &data.device_beside(), keys, true).await?;
    // The last sync `device.toml` records was the old database's; the new one has none yet.
    let mut settings = DeviceSettings::read(data).map_err(InitError::Settings)?;
    if settings.synced_at.take().is_some() {
        settings.write(data).map_err(InitError::Settings)?;
    }
    Ok(waiting(&db).await)
}

/// What `nxs device join --request` returns for `db`, which waits to be paired.
async fn waiting(db: &Db) -> Joining {
    let invitation = db.invitation().await.to_string();
    Joining {
        member_id: db.member().to_string(),
        account_fingerprint: None,
        account_identity: None,
        state: JoinState::Waiting,
        invitation,
    }
}

/// Completes the pairing of the new device in `data` with the `answer` a device of the account
/// gave, and returns its invitation, which now carries the account's certificate.
pub async fn complete(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    answer: &str,
) -> Result<Joining, DeviceJoinError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let db = open_waiting(dir, data, &data.device(), keys, false).await?;
    let parsed: PairingAnswer =
        answer
            .trim()
            .parse()
            .map_err(|e: SdkError| DeviceJoinError::Pairing {
                message: e.to_string(),
            })?;
    if let Err(e) = db.account().complete_pairing(&parsed).await {
        return Err(match e.code() {
            ErrorCode::NotAllowed => DeviceJoinError::InAccount {
                identity: db.account().identity(),
            },
            ErrorCode::InvalidValue | ErrorCode::InvalidCertificate => DeviceJoinError::Pairing {
                message: e.to_string(),
            },
            _ => DeviceJoinError::Open(InitError::from(e)),
        });
    }
    let invitation = db.invitation().await;
    Ok(Joining {
        member_id: db.member().to_string(),
        account_fingerprint: Some(invitation.fingerprint().to_string()),
        account_identity: db.account().identity(),
        state: JoinState::Paired,
        invitation: invitation.to_string(),
    })
}

/// Pairs the device of `invitation` into the account of the member `opened` runs as, and returns
/// the answer it completes its pairing with.
pub async fn pair(opened: &Opened, invitation: &str) -> Result<DevicePaired, DeviceJoinError> {
    let parsed: Invitation =
        invitation
            .trim()
            .parse()
            .map_err(|e: SdkError| DeviceJoinError::NotAnInvitation {
                message: e.to_string(),
            })?;
    let before = members::paired::before(opened).await.map_err(database)?;
    let paired = opened
        .db()
        .account()
        .pair(PairKind::Device, &parsed)
        .await
        .map_err(|e| match e.code() {
            ErrorCode::NotAllowed | ErrorCode::InvalidValue | ErrorCode::InvalidCertificate => {
                DeviceJoinError::NotAllowed {
                    message: e.to_string(),
                }
            }
            _ => DeviceJoinError::Open(InitError::from(e)),
        })?;
    members::paired::write(opened, &before, parsed.member())
        .await
        .map_err(database)?;
    let member_id = parsed.member().to_string();
    let account = opened.db().invitation().await.fingerprint().to_string();
    let confirmation = pairing_confirmed::after_pairing(opened).await;
    Ok(DevicePaired {
        member_id,
        account_fingerprint: Some(account),
        account_identity: opened.db().account().identity(),
        state: JoinState::Paired,
        answer: paired.answer.to_string(),
        confirmation,
    })
}

/// Pairs the waiting device of `invitation` into the account of the member `opened` runs as, as
/// [`pair`] does, and sends it the answer through the relay, sealed to its keys, instead of
/// returning it (RFC 0012, "Leg 2: the pairing"; NoCentralDB RFC 0019, "One scan, the answer
/// through the mailbox"). The device of the invitation must wait for an answer from this account;
/// one that waits no longer is [`DeviceJoinError::Expired`]. This device writes the new device's
/// records with its own role, as it does for [`pair`]. It catches up on the account's spaces
/// first, so the new device joins every one of them in the pairing (NXS-630); one that does not
/// within [`crate::pairing_catch_up::CATCH_UP`] is [`DeviceJoinError::NotCaughtUp`], and nothing
/// is paired.
pub async fn pair_through_relay(
    opened: &Opened,
    invitation: &str,
) -> Result<DevicePaired, DeviceJoinError> {
    let parsed: Invitation =
        invitation
            .trim()
            .parse()
            .map_err(|e: SdkError| DeviceJoinError::NotAnInvitation {
                message: e.to_string(),
            })?;
    crate::pairing_catch_up::caught_up(opened, crate::pairing_catch_up::CATCH_UP)
        .await
        .map_err(DeviceJoinError::NotCaughtUp)?;
    let before = members::paired::before(opened).await.map_err(database)?;
    opened
        .db()
        .account()
        .pair_through_relay(PairKind::Device, &parsed)
        .await
        .map_err(|e| match e.code() {
            ErrorCode::PairingExpired => DeviceJoinError::Expired {
                reason: Closed::of(&e),
            },
            ErrorCode::NotAllowed
            | ErrorCode::InvalidValue
            | ErrorCode::InvalidCertificate
            | ErrorCode::UnknownMailbox => DeviceJoinError::NotAllowed {
                message: e.to_string(),
            },
            _ => DeviceJoinError::Open(InitError::from(e)),
        })?;
    members::paired::write(opened, &before, parsed.member())
        .await
        .map_err(database)?;
    let confirmation = pairing_confirmed::after_pairing(opened).await;
    Ok(DevicePaired {
        member_id: parsed.member().to_string(),
        account_fingerprint: Some(opened.db().invitation().await.fingerprint().to_string()),
        account_identity: opened.db().account().identity(),
        state: JoinState::Paired,
        answer: String::new(),
        confirmation,
    })
}

/// This device's wait for an answer from an account through the relay, from [`wait_for_pairing`]:
/// the wait runs on a thread with a Tokio runtime of its own, since the SDK's wait reads Tokio's
/// timers, and dropping the handle withdraws it at the relay. Native only, like pm's wait on its
/// request (`crate::session`): the browser waits through the browser package.
#[cfg(not(target_arch = "wasm32"))]
pub struct RelayWait {
    /// What became of the wait: `Err(None)` once it was withdrawn.
    done: tokio::sync::oneshot::Receiver<Result<(), Option<SdkError>>>,
    _cancel: tokio::sync::oneshot::Sender<()>,
}

#[cfg(not(target_arch = "wasm32"))]
impl fmt::Debug for RelayWait {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelayWait").finish_non_exhaustive()
    }
}

/// Tells the relay that the database `opened` runs on, waiting to be paired, waits for an answer
/// from the account `identity` (RFC 0012, "Leg 2: the pairing", `join=nxs`; NoCentralDB RFC 0019,
/// "One scan, the answer through the mailbox"). It posts nothing to the mailbox. The wait is open
/// at the relay when this returns.
#[cfg(not(target_arch = "wasm32"))]
pub async fn wait_for_pairing(
    opened: &Opened,
    identity: &str,
) -> Result<RelayWait, DeviceJoinError> {
    let wait = opened
        .db()
        .account()
        .wait_for_pairing(identity)
        .await
        .map_err(|e| match e.code() {
            ErrorCode::NotAllowed | ErrorCode::InvalidValue | ErrorCode::UnknownMailbox => {
                DeviceJoinError::NotAllowed {
                    message: e.to_string(),
                }
            }
            _ => DeviceJoinError::Open(InitError::from(e)),
        })?;
    let (done_tx, done) = tokio::sync::oneshot::channel();
    let (cancel, cancelled) = tokio::sync::oneshot::channel::<()>();
    let started = std::thread::Builder::new()
        .name("nxs-pairing-wait".to_owned())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
            else {
                return;
            };
            let outcome = runtime.block_on(async {
                tokio::select! {
                    completed = wait.completed() => completed.map(|_| ()).map_err(Some),
                    _ = cancelled => {
                        let _ = wait.withdraw().await;
                        Err(None)
                    }
                }
            });
            let _ = done_tx.send(outcome);
        });
    drop(started);
    Ok(RelayWait {
        done,
        _cancel: cancel,
    })
}

#[cfg(not(target_arch = "wasm32"))]
impl RelayWait {
    /// Waits until a device of the account paired this database and the pairing completed. A wait
    /// that lapsed or was withdrawn is [`DeviceJoinError::Expired`]; an answer not of the account
    /// waited for changes nothing and is [`DeviceJoinError::Pairing`].
    pub async fn completed(self) -> Result<(), DeviceJoinError> {
        match self.done.await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(None)) | Err(_) => Err(DeviceJoinError::Expired { reason: None }),
            Ok(Err(Some(e))) => Err(match e.code() {
                ErrorCode::PairingExpired => DeviceJoinError::Expired {
                    reason: Closed::of(&e),
                },
                ErrorCode::InvalidCertificate | ErrorCode::InvalidValue => {
                    DeviceJoinError::Pairing {
                        message: e.to_string(),
                    }
                }
                _ => DeviceJoinError::Open(InitError::from(e)),
            }),
        }
    }
}

/// Writes this device's own records in the spaces it was paired into that hold none of it, with
/// the role another device of its account holds there (NXS-451); how many it wrote.
pub async fn write_own_records(opened: &Opened) -> Result<usize, DeviceJoinError> {
    members::own::write(opened).await.map_err(database)
}

/// Writes the records of this device's account's other devices in the spaces where this device
/// holds a role and they hold no record, with that role (NXS-275): the devices NoCentralDB added
/// to a space this device created; how many it wrote.
pub async fn write_account_records(opened: &Opened) -> Result<usize, DeviceJoinError> {
    members::own::write_account(opened).await.map_err(database)
}

/// Waits, at most `timeout`, until each open space where this device holds a role holds another
/// device of its account, which NoCentralDB adds once the account space reached this device
/// (NXS-672): the setup's wait before [`write_account_records`]. It waits for one, not for all of
/// them. Gives whether one came in time.
pub async fn wait_for_account_devices(
    opened: &Opened,
    timeout: std::time::Duration,
) -> Result<bool, DeviceJoinError> {
    members::own::wait_for_account(opened, timeout)
        .await
        .map_err(database)
}

/// Opens the device database at `database` in `data` as one waiting to be paired: creating it
/// when `create` allows and there is none, and refusing one that belongs to an account.
async fn open_waiting(
    dir: &Path,
    data: &DataDir,
    database: &Path,
    keys: DeviceKeys,
    create: bool,
) -> Result<Db, DeviceJoinError> {
    // A checkout whose `nexus-flow.toml` names no space yet is its own root, as for `nxs init`:
    // `nxs sync` pairs before it finds or creates the space (RFC 0012, "The space, found or
    // created").
    let root = match RepoRoot::find(dir) {
        Ok(root) => root,
        Err(crate::repo_root::RootError::NotFound { .. }) => RepoRoot::at(dir),
        Err(e) => return Err(InitError::from(e).into()),
    };
    root.check_data_dir(data).map_err(InitError::from)?;
    let exists = database.exists();
    if !exists && !create {
        return Err(DeviceJoinError::NotRequested);
    }
    data.open().map_err(|error| InitError::DataDir {
        path: data.root().to_path_buf(),
        error,
    })?;
    // Only a new database is opened for pairing; one that exists keeps what it is, and is read.
    let options = OpenOptions::new(model::LOCK).path(database);
    let options = if exists { options } else { options.pairing() };
    let options = match keys.of(database) {
        DeviceKeys::KeyStore => options,
        DeviceKeys::File(file) => options.key_file(file),
    };
    #[cfg(not(target_arch = "wasm32"))]
    crate::database_lock::before_open(database)?;
    let db = Db::open(options).await.map_err(InitError::from)?;
    if exists && belongs_to_account(&db) {
        return Err(DeviceJoinError::InAccount {
            identity: db.account().identity(),
        });
    }
    Ok(db)
}

/// Whether `db` belongs to an account: whether it created, paired into or recovered one
/// (`Account::origin()`; NoCentralDB RFC 0010, "The account space"). A database waiting to be
/// paired has no origin yet.
fn belongs_to_account(db: &Db) -> bool {
    db.account().origin().is_some()
}

fn database(e: members::MemberError) -> DeviceJoinError {
    DeviceJoinError::Open(InitError::Database {
        message: e.to_string(),
    })
}

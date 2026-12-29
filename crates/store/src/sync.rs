//! Sync (RFC 0001, "Sync"): a member's database syncs while it is open, through the relay the
//! member's own settings name: the device's in `device.toml`, a session's in its folder's
//! `member.toml` (NXS-230). The SDK has no one-shot sync call, so [`wait`] waits on an open
//! database until nothing is behind or unconfirmed, [`sync`] opens one and waits, and [`status`]
//! and [`status_as`] read the local database without the network. Keeping a database open keeps
//! it syncing.
//!
//! The SDK reports no time of the last sync, so nxs records it in the member's settings whenever
//! it finds nothing behind or unconfirmed (NEX-102).
//!
//! The wait polls the SDK's reports on the calling thread: the SDK syncs on a thread of its own,
//! and nxs brings no async runtime.
//!
//! A database opened while another handle of the same files syncs, such as the database of a
//! command that returned while its push was answered, can count changes as unconfirmed that the
//! relay confirmed, and no sync on that open corrects it (NoCentralDB's NXS-320). Until NXS-320 is
//! fixed, the wait opens the database again once it is connected with nothing behind and the
//! same changes unconfirmed for [`STUCK`] (NXS-317), also while the relay has stopped a space the
//! member left, as every space a session's member leaves before it ends (NXS-431). A connected
//! database that goes on without a space the wait waits for is connected again (NXS-598,
//! [`crate::unheld`]).

use std::fmt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use nocentraldb::{Connection, SpaceModel};

use crate::clock::{self, Instant};
use crate::config::Config;
use crate::coordination;
use crate::data_dir::DataDir;
use crate::device::{
    read_admission, write_admission, Admission, DeviceSettings, Manufaktio, RelayUrl,
    SettingsError, SignIn, ADMISSION_FILE,
};
use crate::genesis_text::{Copied, GenesisTextError};
use crate::id::{SessionId, SpaceId};
use crate::member_select::{RunAs, SessionFiles};
use crate::not_added;
use crate::open::{DeviceKeys, InitError, Network};
use crate::opened::{repository_on, Opened};
use crate::repo_root::RepoRoot;
use crate::space_coordination;
use crate::token_relay::RelayError;
use crate::unheld::{self, Unheld};

/// How often a wait looks at the SDK's reports.
pub(crate) const POLL: Duration = Duration::from_millis(100);

/// How long a wait lets a connected, syncing database with nothing behind keep the same changes
/// unconfirmed before it opens the database again: a push the relay answers takes milliseconds.
/// A stop-gap for NXS-320, removed with its fix.
const STUCK: Duration = Duration::from_secs(2);

/// What `nxs sync --status` reports (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SyncStatus {
    /// The member's id, as 64 hex digits; `None` while the database holds none of the
    /// repository's spaces.
    pub member: Option<String>,
    /// The relay the database syncs through; `None` in island mode.
    pub relay: Option<RelayUrl>,
    /// Whether the device's sign-in to manufakt.io holds, from what the last renewal of its relay
    /// token recorded; `None` on a member that does not sync through manufakt.io's relay.
    pub sign_in: Option<SignIn>,
    /// When a session's sign-in to manufakt.io ends, in seconds since the Unix epoch, as it
    /// recorded it (RFC 0012, "Long-running sessions"); `None` on a device and on a session that
    /// is not signed in.
    pub signed_in_until: Option<u64>,
    /// How the member's last call of manufakt.io's `relayApi.admission` ended, as it recorded it;
    /// `None` on a member that does not sync through manufakt.io's relay or never asked (NXS-502).
    pub admission: Option<Admission>,
    /// This member's changes no relay has confirmed yet.
    pub unconfirmed: u64,
    /// When a sync last found nothing behind or unconfirmed, in seconds since the Unix epoch.
    pub synced_at: Option<u64>,
    /// The spaces whose changes the relay refused, such as a space a relay that does not allow
    /// its creator refused with `not_allowed`; empty when the relay refused nothing.
    pub refused: Vec<SpaceRefused>,
    /// What the step from git into the space did, which a sync runs after it pulled (RFC 0004,
    /// "When it is written"): `None` when it did not run, such as for a status read from the local
    /// database alone, and an error when it failed, which fails no sync.
    pub genesis: Option<Result<Copied, GenesisTextError>>,
    /// The spaces `nexus-flow.toml` names beside the repository space that this member was never
    /// added to, such as the coordination space for a pm paired before it existed (NXS-652): the
    /// sync does not wait for them. Empty when there is none.
    pub not_added: Vec<SpaceNotAdded>,
    /// The coordination the checkout's `nexus-flow.toml` named where it disagreed with the
    /// repository space's `spaceCoordination` record, which this sync rewrote it from (RFC 0013,
    /// "The coordination join lives in the spaces"); `None` when they agree, when there is no
    /// record, or for a status read from the local database alone.
    pub coordination_file_stale: Option<CoordinationFileStale>,
}

/// A checkout whose `nexus-flow.toml` named another coordination than the repository space's
/// record, or none: the file is a cache of the record, which commands follow (RFC 0013, "The
/// coordination join lives in the spaces").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CoordinationFileStale {
    /// The coordination the file named; `None` when it named none.
    pub file: Option<String>,
    /// The coordination the record names.
    pub record: SpaceId,
    /// Whether this sync rewrote the file to name `record`; `false` when the file's layout left
    /// no place for the line, which then has to be changed by hand.
    pub rewritten: bool,
}

/// A space `nexus-flow.toml` names, beside the repository space, that this member is not a
/// member of: the relay's `welcome` on a fresh connection did not name it (NXS-652).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceNotAdded {
    pub space: SpaceId,
    /// Its kind as the store names it, such as `coordination`.
    pub kind: &'static str,
}

/// Changes of one space that the relay refused, by the relay's code. They stay on this device
/// and reach no other member (RFC 0001, "Creating and finding a space").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceRefused {
    pub space: SpaceId,
    /// The relay's code for the space's first refused change, such as `not_allowed`; never the
    /// relay's own text.
    pub code: String,
    /// How many of this member's changes in the space the relay refused.
    pub changes: u64,
}

/// The codes of a genesis the relay did not admit: the relay's `not_allowed`, and the reasons
/// NoCentralDB records when the admission it fetched for the genesis failed (RFC 0015, "In the
/// SDK"; NOC-984).
const NOT_ADMITTED: [&str; 4] = [
    "not_allowed",
    "admission_failed",
    "admission_invalid",
    "admission_refused",
];

impl SpaceRefused {
    /// Whether the relay did not admit the space's genesis.
    pub fn not_admitted(&self) -> bool {
        NOT_ADMITTED.contains(&self.code.as_str())
    }

    /// What the code means, for a person; `None` for a code that says enough by itself, or that
    /// this version does not know.
    pub fn reason(&self) -> Option<&'static str> {
        match self.code.as_str() {
            "not_allowed" => Some("the relay does not let this member create the space"),
            "admission_failed" => Some("no admission could be had for the new space"),
            "admission_invalid" => Some("the admission had for the new space is no admission"),
            "admission_refused" => Some("the relay did not take the admission for the new space"),
            _ => None,
        }
    }
}

/// What a sync that timed out still waited for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Behind {
    /// The relay connection: `connected`, `connecting`, `offline`, `paused` or `none`.
    pub connection: &'static str,
    /// The SDK's last sync error, by its code; never content.
    pub error: Option<String>,
    /// This member's changes the relay has not confirmed.
    pub unconfirmed: u64,
    /// Each of the repository's spaces that is not synced yet.
    pub spaces: Vec<SpaceBehind>,
}

/// One space that is not synced yet.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpaceBehind {
    pub space: SpaceId,
    /// Whether the database holds any of it.
    pub held: bool,
    /// Whether a pull reached the relay's head since the database opened.
    pub initial_sync_complete: bool,
    /// How many relay positions the member heard of but has not folded.
    pub behind: u64,
}

impl fmt::Display for Behind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "the relay connection is {}", self.connection)?;
        if let Some(error) = &self.error {
            write!(f, " ({error})")?;
        }
        write!(f, "; {} unconfirmed", self.unconfirmed)?;
        for space in &self.spaces {
            write!(f, "; space {}: ", space.space)?;
            if !space.held {
                f.write_str("not held yet")?;
            } else if !space.initial_sync_complete {
                write!(f, "initial sync not complete, {} behind", space.behind)?;
            } else {
                write!(f, "{} behind", space.behind)?;
            }
        }
        Ok(())
    }
}

/// Why sync did not finish.
#[derive(Debug)]
pub enum SyncError {
    /// The repository, its settings or the database could not be opened.
    Open(InitError),
    /// No relay is set: the database is in island mode and has nothing to sync with.
    NoRelay,
    /// The timeout passed while something was still behind or unconfirmed.
    TimedOut(Behind),
    /// The relay refused changes of these spaces: they stay on this device.
    Refused(Vec<SpaceRefused>),
    /// The token-gated relay's function answered that the person must sign in again, so the
    /// member's changes cannot reach the relay (RFC 0001, "When the sign-in lapses"). The
    /// `reason` names which cause ended the sync (NXS-503).
    SignInRequired {
        /// Why the sign-in is gone, such as the status and method the backend answered with, the
        /// broker's refusal, or the stage the member is not signed in to.
        reason: String,
    },
    /// The key store that holds the sign-in to the relay's backend could not be read, so no relay
    /// token can be had; signing in again does not help (NXS-503).
    KeyStore {
        /// Why the key store could not be read, in the key store's own words.
        reason: String,
    },
    /// The key store holds the sign-in to the relay's backend but refuses it to this build, so no
    /// relay token can be had; signing in again does not help (NXS-576).
    KeyStoreAccessDenied {
        /// Which item the key store refused, and what to do.
        reason: String,
    },
}

impl fmt::Display for SyncError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SyncError::Open(e) => e.fmt(f),
            SyncError::NoRelay => f.write_str(
                "no relay is set, so the space stays on this device in island mode; nxs sync --relay <url> sets one",
            ),
            SyncError::TimedOut(behind) => write!(f, "sync timed out: {behind}"),
            SyncError::SignInRequired { reason } => write!(
                f,
                "the sign-in to the relay's backend is gone ({reason}), so no relay token can be had: run nxs sign-in again",
            ),
            SyncError::KeyStore { reason } | SyncError::KeyStoreAccessDenied { reason } => {
                write!(f, "{reason}, so no relay token can be had")
            }
            SyncError::Refused(refused) => {
                f.write_str("the relay refused changes, which stay on this device and reach no other member")?;
                for space in refused {
                    write!(
                        f,
                        "; space {}: {} refused, first with {}",
                        space.space, space.changes, space.code
                    )?;
                    if let Some(reason) = space.reason() {
                        write!(f, " ({reason})")?;
                    }
                }
                Ok(())
            }
        }
    }
}

impl std::error::Error for SyncError {}

impl From<InitError> for SyncError {
    fn from(e: InitError) -> Self {
        SyncError::Open(e)
    }
}

impl From<SettingsError> for SyncError {
    fn from(e: SettingsError) -> Self {
        SyncError::Open(InitError::Settings(e))
    }
}

/// Sets the relay the device's database syncs through, in its settings in `data`; the time of
/// the last sync is kept.
pub fn set_relay(data: &DataDir, relay: &RelayUrl) -> Result<(), SettingsError> {
    let mut settings = DeviceSettings::read(data)?;
    settings.relay = Some(relay.clone());
    settings.write(data)
}

/// Records the device's sign-in to manufakt.io at `stage` in its settings in `data`; the time of
/// the last sync is kept, and no renewal has run yet. The device's relay becomes the stage's,
/// which only a token-gated relay function reaches (`crate::token_relay`), so the fixed relay is
/// cleared: a plain open of the database then connects to no relay without a token.
pub fn set_manufaktio(data: &DataDir, stage: &str) -> Result<(), SettingsError> {
    let mut settings = DeviceSettings::read(data)?;
    settings.relay = None;
    settings.manufaktio = Some(Manufaktio {
        stage: stage.to_owned(),
        sign_in: None,
        signed_in_until: None,
    });
    settings.write(data)
}

/// Removes the device's sign-in to manufakt.io from its settings in `data`, as `nxs sign-out`
/// does; the relay and the time of the last sync are kept.
pub fn clear_manufaktio(data: &DataDir) -> Result<(), SettingsError> {
    let mut settings = DeviceSettings::read(data)?;
    settings.manufaktio = None;
    settings.write(data)
}

/// Records what a renewal of the device's relay token found, when the device is signed in to
/// manufakt.io; a device that is not keeps its settings as they are. Written only when it changes.
pub fn record_sign_in(data: &DataDir, sign_in: SignIn) -> Result<(), SettingsError> {
    let mut settings = DeviceSettings::read(data)?;
    match &mut settings.manufaktio {
        Some(m) if m.sign_in != Some(sign_in) => m.sign_in = Some(sign_in),
        _ => return Ok(()),
    }
    settings.write(data)
}

/// Records how the device's last call of `relayApi.admission` ended, in the file of its own
/// beside its settings in `data`, best effort: written only when it changes, and a write that
/// fails is dropped, since the record only explains a refusal (NXS-502).
pub fn record_admission(data: &DataDir, admission: Admission) {
    if data.open().is_ok() {
        record_beside(&data.settings(), &admission);
    }
}

/// Writes `admission` into the admission file beside the settings file `settings`, when it
/// changes; a failure is dropped.
fn record_beside(settings: &Path, admission: &Admission) {
    let file = settings.with_file_name(ADMISSION_FILE);
    if read_admission(&file).as_ref() != Some(admission) {
        let _ = write_admission(&file, admission);
    }
}

/// Sets the relay the running session `session`'s member syncs through, in its settings in the
/// session's folder; the time of its last sync is kept. A relay other than the one it had leaves
/// the session with no sign-in to manufakt.io: its `[manufaktio]` table goes, since a member
/// database syncs through one relay (RFC 0011, "Reaching manufakt.io's relay"). A session that is
/// not running is refused, and nothing is written.
pub fn set_session_relay(
    data: &DataDir,
    session: &SessionId,
    relay: &RelayUrl,
) -> Result<(), InitError> {
    let files = SessionFiles::of(data, session);
    if !files.running() {
        return Err(InitError::NoSession {
            session: session.clone(),
            folder: files.folder,
        });
    }
    let mut settings = DeviceSettings::read_file(&files.settings)?;
    if settings.relay.as_ref() != Some(relay) {
        settings.manufaktio = None;
    }
    settings.relay = Some(relay.clone());
    Ok(settings.write_file(&files.settings)?)
}

/// Records the running session `session`'s sign-in to manufakt.io at `stage` in its settings in
/// the session's folder (RFC 0011, "Signing in with a device code"): the session's relay becomes
/// `relay`, the stage's, and its sign-in ends at `signed_in_until`; the time of its last sync is
/// kept. A session that is not running is refused, and nothing is written.
pub fn set_session_manufaktio(
    data: &DataDir,
    session: &SessionId,
    stage: &str,
    relay: &RelayUrl,
    signed_in_until: u64,
) -> Result<(), InitError> {
    let files = running(data, session)?;
    let mut settings = DeviceSettings::read_file(&files.settings)?;
    settings.relay = Some(relay.clone());
    settings.manufaktio = Some(Manufaktio {
        stage: stage.to_owned(),
        sign_in: None,
        signed_in_until: Some(signed_in_until),
    });
    Ok(settings.write_file(&files.settings)?)
}

/// Records what a renewal of the running session `session`'s relay token found, in its settings
/// in the session's folder, when the session is signed in to manufakt.io; a session that is not
/// keeps its settings as they are. Written only when it changes (RFC 0011, "Reaching manufakt.io's
/// relay"). A session that is not running is refused.
pub fn record_session_sign_in(
    data: &DataDir,
    session: &SessionId,
    sign_in: SignIn,
) -> Result<(), InitError> {
    let files = running(data, session)?;
    let mut settings = DeviceSettings::read_file(&files.settings)?;
    match &mut settings.manufaktio {
        Some(m) if m.sign_in != Some(sign_in) => m.sign_in = Some(sign_in),
        _ => return Ok(()),
    }
    Ok(settings.write_file(&files.settings)?)
}

/// Records how the running session `session`'s last call of `relayApi.admission` ended, in the
/// file of its own beside its settings in the session's folder, as [`record_admission`] does for
/// the device. A session that is not running is refused.
pub fn record_session_admission(
    data: &DataDir,
    session: &SessionId,
    admission: Admission,
) -> Result<(), InitError> {
    let files = running(data, session)?;
    record_beside(&files.settings, &admission);
    Ok(())
}

/// Removes the running session `session`'s sign-in to manufakt.io from its settings, as `nxs
/// sign-out` does as a session; its relay and the time of its last sync are kept. A session that
/// is not running is refused.
pub fn clear_session_manufaktio(data: &DataDir, session: &SessionId) -> Result<(), InitError> {
    let files = running(data, session)?;
    let mut settings = DeviceSettings::read_file(&files.settings)?;
    if settings.manufaktio.take().is_none() {
        return Ok(());
    }
    Ok(settings.write_file(&files.settings)?)
}

/// The files of the running session `session`; a session that is not running is refused.
fn running(data: &DataDir, session: &SessionId) -> Result<SessionFiles, InitError> {
    let files = SessionFiles::of(data, session);
    if !files.running() {
        return Err(InitError::NoSession {
            session: session.clone(),
            folder: files.folder,
        });
    }
    Ok(files)
}

/// The sync state of the device's database for the repository at or above `dir`, from the local
/// database alone: it is opened off the network.
pub async fn status(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<SyncStatus, SyncError> {
    status_as(dir, data, RunAs::Device(keys)).await
}

/// [`status`] of the database of the member `run_as` names: the device's or a running session's.
pub async fn status_as(dir: &Path, data: &DataDir, run_as: RunAs) -> Result<SyncStatus, SyncError> {
    let opened = repository_on(dir, data, run_as, Network::Offline).await?;
    report(&opened).await
}

/// Opens the device's database for the repository at or above `dir` and [`wait`]s on it.
pub async fn sync(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    timeout: Option<Duration>,
) -> Result<SyncStatus, SyncError> {
    if DeviceSettings::read(data)?.relay.is_none() {
        return Err(SyncError::NoRelay);
    }
    let mut opened = repository_on(dir, data, RunAs::Device(keys), Network::Relay).await?;
    wait(&mut opened, timeout).await
}

/// Waits until nothing in `opened` is behind or unconfirmed, records the time, and reports the
/// sync state. With `timeout`, a wait that outlasts it ends in [`SyncError::TimedOut`] with what
/// is still behind. When the relay refused changes of a space, such as a relay that does not
/// allow the space's creator, the wait ends in [`SyncError::Refused`] once nothing else is behind,
/// and no sync is recorded: those changes never leave this device. A database opened without a
/// relay, in island mode, has nothing to wait for, and it ends in [`SyncError::NoRelay`].
pub async fn wait(opened: &mut Opened, timeout: Option<Duration>) -> Result<SyncStatus, SyncError> {
    if opened.relay().is_none() && opened.token().is_none() {
        return Err(SyncError::NoRelay);
    }
    let deadline = timeout.map(|t| Instant::now() + t);
    let mut stuck = Stuck::default();
    let mut unheld = Unheld::default();
    let mut welcomed = false;
    loop {
        match opened.token().and_then(|t| t.lapse()) {
            Some(RelayError::SignInRequired(reason)) => {
                return Err(SyncError::SignInRequired { reason })
            }
            Some(RelayError::KeyStore(reason)) => return Err(SyncError::KeyStore { reason }),
            Some(RelayError::KeyStoreAccessDenied(reason)) => {
                return Err(SyncError::KeyStoreAccessDenied { reason })
            }
            Some(RelayError::Unavailable) | None => {}
        }
        let mut behind = behind(opened).await?;
        let not_added = not_added::take(opened, &mut behind, welcomed).await?;
        // A genesis the relay did not admit on this connection holds the space's later changes
        // back, unconfirmed, until the next connection (NOC-984): nothing more comes of waiting.
        if behind.as_ref().is_some_and(only_unconfirmed) {
            let refused = refused(opened);
            if refused.iter().any(SpaceRefused::not_admitted) {
                return Err(SyncError::Refused(refused));
            }
        }
        if stuck.reopen(behind.as_ref()) && opened.reopen().await? {
            stuck = Stuck::default();
            continue;
        }
        if unheld.reconnect(behind.as_ref().is_some_and(unheld_space)) {
            unheld::reconnect(opened).await;
            welcomed = true;
            continue;
        }
        match behind {
            None => {
                let refused = refused(opened);
                if !refused.is_empty() {
                    return Err(SyncError::Refused(refused));
                }
                if let Some(file) = settings_file(opened) {
                    record(&file)?;
                }
                let mut status = report(opened).await?;
                status.not_added = not_added;
                status.coordination_file_stale = rewrite_coordination(opened).await?;
                return Ok(status);
            }
            Some(behind) if deadline.is_some_and(|d| Instant::now() >= d) => {
                return Err(SyncError::TimedOut(behind))
            }
            Some(_) => clock::sleep(POLL).await,
        }
    }
}

/// Waits until the relay has confirmed every change of `opened`'s member, whatever its spaces
/// are behind: what `nxs session end` waits for before it deletes the database (RFC 0001,
/// "Ending a session's member"). With `timeout`, a wait that outlasts it ends in
/// [`SyncError::TimedOut`] with what is still unconfirmed. It also ends once the relay refused a
/// change, which no relay will confirm: whether NoCentralDB counts a refused change as
/// unconfirmed is open (NOC-951), and the caller refuses to delete either way (NXS-475). A
/// database opened without a relay ends in [`SyncError::NoRelay`].
pub(crate) async fn confirm(
    opened: &mut Opened,
    timeout: Option<Duration>,
) -> Result<(), SyncError> {
    if opened.relay().is_none() && opened.token().is_none() {
        return Err(SyncError::NoRelay);
    }
    let deadline = timeout.map(|t| Instant::now() + t);
    let mut stuck = Stuck::default();
    loop {
        let sync = opened.db().sync().current();
        if sync.unconfirmed == 0 || sync.refused > 0 {
            return Ok(());
        }
        let behind = Behind {
            connection: connection(sync.connection),
            error: sync.error,
            unconfirmed: sync.unconfirmed,
            spaces: Vec::new(),
        };
        if stuck.reopen(Some(&behind)) && opened.reopen().await? {
            stuck = Stuck::default();
            continue;
        }
        if deadline.is_some_and(|d| Instant::now() >= d) {
            return Err(SyncError::TimedOut(behind));
        }
        clock::sleep(POLL).await;
    }
}

/// Since when a wait has seen a connected database with nothing behind keep the same number of
/// changes unconfirmed (NXS-320).
#[derive(Default)]
struct Stuck {
    since: Option<(Instant, u64)>,
}

impl Stuck {
    /// Records what the wait sees now; whether the database has been stuck for [`STUCK`], so the
    /// wait opens it again.
    fn reopen(&mut self, behind: Option<&Behind>) -> bool {
        let unconfirmed = match behind {
            Some(b) if b.connection == "connected" && syncing(&b.error) && b.spaces.is_empty() => {
                b.unconfirmed
            }
            _ => 0,
        };
        if unconfirmed == 0 {
            self.since = None;
            return false;
        }
        match self.since {
            Some((at, count)) if count == unconfirmed => at.elapsed() >= STUCK,
            _ => {
                self.since = Some((Instant::now(), unconfirmed));
                false
            }
        }
    }
}

/// Whether a connection with the SDK's last error `error` still syncs: one with none, or one
/// whose relay stopped a space this member left or was removed from (`not_member`,
/// `removed_member`), as every space a session's member leaves before it ends is (NXS-431). Such
/// a stop ends that space alone, and the connection goes on with the others.
pub(crate) fn syncing(error: &Option<String>) -> bool {
    matches!(
        error.as_deref(),
        None | Some("not_member") | Some("removed_member")
    )
}

/// What is still behind or unconfirmed; `None` when nothing is.
pub(crate) async fn behind(opened: &mut Opened) -> Result<Option<Behind>, InitError> {
    opened.refresh().await?;
    let sync = opened.db().sync().current();
    let mut spaces: Vec<SpaceBehind> = opened
        .spaces()
        .iter()
        .map(|(id, space)| {
            let status = space.as_ref().map(|space| space.status().current());
            SpaceBehind {
                space: *id,
                held: space.is_some(),
                initial_sync_complete: status.as_ref().is_some_and(|s| s.initial_sync_complete),
                behind: status.map_or(0, |s| s.behind),
            }
        })
        .filter(|s| !s.held || !s.initial_sync_complete || s.behind > 0)
        .collect();
    if opened.session().is_some() {
        spaces.extend(beside(opened).await?);
    }
    let connected = sync.connection == Connection::Connected;
    if connected && sync.unconfirmed == 0 && spaces.is_empty() {
        return Ok(None);
    }
    Ok(Some(Behind {
        connection: connection(sync.connection),
        error: sync.error,
        unconfirmed: sync.unconfirmed,
        spaces,
    }))
}

/// The spaces of a session's database beside the open ones that are still behind: those it is
/// joining, and those it holds whose first sync is not complete or that are behind. They are the
/// spaces pm added the session to beside the repository space, its ad-hoc space (RFC 0001, "Roles
/// in a space"), which `nexus-flow.toml` does not name, so a session's sync also brings its role
/// record.
async fn beside(opened: &Opened) -> Result<Vec<SpaceBehind>, InitError> {
    let mut behind = Vec::new();
    for info in opened.db().spaces().list().await? {
        let id = SpaceId(info.id);
        if opened.held(&id).is_some() || info.model == Some(SpaceModel::Another) {
            continue;
        }
        let status = match info.joining {
            true => None,
            false => opened.copy(&id).await?.map(|s| s.status().current()),
        };
        let held = status.is_some();
        let initial_sync_complete = status.as_ref().is_some_and(|s| s.initial_sync_complete);
        let space_behind = status.map_or(0, |s| s.behind);
        if !held || !initial_sync_complete || space_behind > 0 {
            behind.push(SpaceBehind {
                space: id,
                held,
                initial_sync_complete,
                behind: space_behind,
            });
        }
    }
    Ok(behind)
}

/// The sync state of `opened`, with the settings of its member: the device's, or the session's
/// own, never the device's for a session.
pub async fn report(opened: &Opened) -> Result<SyncStatus, SyncError> {
    let settings = match settings_file(opened) {
        Some(file) => DeviceSettings::read_file(&file)?,
        None => DeviceSettings::default(),
    };
    Ok(SyncStatus {
        member: member(opened).await?,
        relay: settings.relay.clone(),
        sign_in: settings.sign_in(),
        signed_in_until: settings.signed_in_until(),
        admission: match (settings.sign_in(), settings_file(opened)) {
            (Some(_), Some(file)) => read_admission(&file.with_file_name(ADMISSION_FILE)),
            _ => None,
        },
        unconfirmed: opened.db().sync().current().unconfirmed,
        synced_at: settings.synced_at,
        refused: refused(opened),
        genesis: None,
        not_added: Vec::new(),
        coordination_file_stale: None,
    })
}

/// Rewrites the coordination of the checkout's `nexus-flow.toml` from the repository space's
/// `spaceCoordination` record where they disagree, and says what the file named (RFC 0013, "The
/// coordination join lives in the spaces"); `None` without a checkout, without a record, or where
/// they agree. A file that cannot be read is left to the next command that reads it, and fails no
/// sync.
async fn rewrite_coordination(opened: &Opened) -> Result<Option<CoordinationFileStale>, SyncError> {
    let Some(checkout) = opened.checkout() else {
        return Ok(None);
    };
    let Some(record) = space_coordination::read(opened)
        .await
        .map_err(InitError::from)?
    else {
        return Ok(None);
    };
    let Ok(root) = RepoRoot::find(&checkout.path) else {
        return Ok(None);
    };
    let Ok(config) = Config::read(&root) else {
        return Ok(None);
    };
    if config.coordination.as_deref() == Some(record.to_string().as_str()) {
        return Ok(None);
    }
    let rewritten = match coordination::plan_rewrite(&root, record) {
        Ok(Some(edit)) => edit.apply().is_ok(),
        Ok(None) => true,
        Err(_) => false,
    };
    Ok(Some(CoordinationFileStale {
        file: config.coordination,
        record,
        rewritten,
    }))
}

/// Whether `behind` waits for a space the database does not hold, on a connection that holds and
/// syncs (NXS-598).
fn unheld_space(behind: &Behind) -> bool {
    behind.connection == "connected"
        && syncing(&behind.error)
        && behind.spaces.iter().any(|s| !s.held)
}

/// Whether all `behind` waits for is the relay's confirmation of this member's changes, on a
/// connection that holds.
fn only_unconfirmed(behind: &Behind) -> bool {
    behind.connection == "connected" && behind.spaces.is_empty()
}

/// The changes the relay refused, one entry per open space that has any. The code is the cause:
/// that of a genesis the relay did not admit, when there is one, otherwise that of the space's
/// first refused change. Once a relay refuses a space's genesis with `not_allowed`, it refuses
/// every later change of the space with `unknown_space`, and a genesis pushed again on a later
/// connection is refused after those (NOC-984).
fn refused(opened: &Opened) -> Vec<SpaceRefused> {
    opened
        .spaces()
        .iter()
        .filter_map(|(id, space)| {
            let refused = space.as_ref()?.status().current().refused;
            let cause = refused
                .iter()
                .find(|r| NOT_ADMITTED.contains(&r.code.as_str()))
                .or(refused.first())?;
            Some(SpaceRefused {
                space: *id,
                code: cause.code.clone(),
                changes: refused.len() as u64,
            })
        })
        .collect()
}

/// The member's id, from the first open space the database holds.
async fn member(opened: &Opened) -> Result<Option<String>, InitError> {
    for space in opened
        .spaces()
        .iter()
        .filter_map(|(_, space)| space.as_ref())
    {
        let members = space.members().list().await?;
        if let Some(me) = members.iter().find(|m| m.is_self) {
            return Ok(Some(me.id.to_string()));
        }
    }
    Ok(None)
}

/// The settings file of the member whose database `opened` is; `None` for a database in memory,
/// which keeps no settings.
fn settings_file(opened: &Opened) -> Option<PathBuf> {
    let data = opened.data()?;
    Some(match opened.session() {
        None => data.settings(),
        Some(session) => SessionFiles::of(data, session).settings,
    })
}

/// Records now as the time of the last sync, in the settings `file`.
fn record(file: &Path) -> Result<(), SettingsError> {
    let mut settings = DeviceSettings::read_file(file)?;
    settings.synced_at = Some(now());
    settings.write_file(file)
}

fn now() -> u64 {
    clock::since_epoch().as_secs()
}

/// The relay connection as a wait reports it.
pub(crate) fn connection(connection: Connection) -> &'static str {
    match connection {
        Connection::Connected => "connected",
        Connection::Connecting => "connecting",
        Connection::Offline => "offline",
        Connection::Paused => "paused",
        Connection::None => "none",
        _ => "unknown",
    }
}

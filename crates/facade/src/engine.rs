//! `Engine`, the seam's entry point (RFC 0001, "The library seam"): a member's database, open on
//! a repository's spaces or on one space by id. Each module RFC adds its reads and writes to it,
//! with derived state computed in the store.
//!
//! `open` and `open_space` take the data directory from the environment (`NXS_DATA_DIR`, else
//! the platform's) and run as the member a command runs as ("Reading and writing"): the session's
//! member when `NXS_SESSION` names a running session, otherwise the device's, whose keys stay in
//! the platform's key store. A caller that keeps them elsewhere, such as a machine with no key
//! store, names both with `open_with` and `open_space_with`, which open the device's member;
//! `as_session` reopens any engine on a running session's member.
//!
//! An engine open on a checkout creates, joins and leaves the repository's coordination space,
//! with the repository's record in it (RFC 0009, "Creating it", "Repositories in the space"):
//! [`Engine::coordination_create`], [`Engine::coordination_join`] and
//! [`Engine::coordination_leave`], the counterparts of `nxs space create-coordination`,
//! `join-coordination` and `leave-coordination`. [`Engine::repositories`], the counterpart of
//! `nxs repository list`, lists the records of the open coordination space.
//!
//! An open engine adds, removes and lists the members of its spaces, each with its role record
//! (RFC 0001, "Members"): [`Engine::member_add`], [`Engine::member_remove`],
//! [`Engine::member_retag`] and [`Engine::members`], the counterparts of `nxs member add`,
//! `remove`, `retag` and `list`.
//!
//! An open engine writes a decision with its topics, subjects and supersessions, after the
//! checks of RFC 0003, "Writing a decision": [`Engine::decision_add`], the counterpart of
//! `nxs decision add`. [`Engine::decisions_with_handle`] finds every decision of a handle, so a
//! writer learns that the handle it wrote was taken already. [`Engine::decisions`],
//! [`Engine::decisions_full`] and [`Engine::decision`], the counterparts of `nxs decision list`,
//! `list --full` and `show`, read the decisions (RFC 0003, "Reading decisions").
//!
//! [`Engine::session_start`] starts a role session's member, and [`Engine::session_end`] ends the
//! session an engine runs as (RFC 0001, "Starting a role session", "Ending a session's member"),
//! the counterparts of `nxs session start` and `end`. [`Engine::session_start_pairing`] starts
//! pm's session for pairing, [`Engine::member_pair`] pairs it into the device's account, and
//! [`Engine::session_complete_pairing`] completes the pairing as pm (RFC 0001, "Starting pm"), the
//! counterparts of `nxs session start --role pm --pairing`, `nxs member pair` and `nxs session
//! complete-pairing`. [`Engine::session_invitation`] gives the session's invitation again, the
//! counterpart of `nxs session invitation`.
//!
//! An open engine adds, changes and edits the goals of the coordination space (RFC 0005):
//! [`Engine::goal_add`], [`Engine::goal_status`] and [`Engine::goal_edit`], the counterparts of
//! `nxs goal add`, `nxs goal status` and `nxs goal edit`.
//!
//! An open engine creates, lists, shows, comments on and moves the requests of the coordination
//! space, acting for the repository a caller passes (RFC 0009): [`Engine::request_create`],
//! [`Engine::requests`], [`Engine::request`], [`Engine::request_comment`] and
//! [`Engine::request_transition`], the counterparts of `nxs request create`, `list`, `show`,
//! `comment`, and `accept`, `decline`, `done` and `reopen`. [`Engine::repository`] gives the record of
//! the checkout's repository, the one `nxs` acts for.
//!
//! An open engine syncs through the relay its member's own settings name (RFC 0001, "Sync"):
//! [`Engine::sync`] waits until nothing is behind or unconfirmed, and [`Engine::sync_status`]
//! reads the sync state of the member a command runs as from the local database without the
//! network. [`set_relay`] sets the device's relay, in the data directory, and
//! [`set_session_relay`] a running session's, in its folder; [`set_relay_from_env`] sets the relay
//! of the member a command runs as. A session never syncs through the device's relay (NXS-230).

use std::collections::BTreeSet;
use std::fmt;
use std::path::Path;
use std::time::Duration;

use crate::genesis;
use crate::install::factory::{Defaults, InstallError};
use crate::install::space as space_install;
use crate::release_notes;
#[cfg(not(target_arch = "wasm32"))]
use crate::write_lock;
use nexus_flow_merge_gate::decide::InputError;
use nexus_flow_merge_gate::rules::GitError;
#[cfg(not(target_arch = "wasm32"))]
use nexus_flow_migrate::command::CommandError as MigrateError;
#[cfg(not(target_arch = "wasm32"))]
use nexus_flow_migrate::decision_files::ImportRefused;
use nexus_flow_store::board::BoardError;
use nexus_flow_store::config::AccountWrite;
use nexus_flow_store::data_dir::{DataDir, DataDirError};
use nexus_flow_store::decisions::{
    self, Decision, DecisionError, DecisionFilter, DecisionIndexLine, DecisionKey, NewDecision,
};
use nexus_flow_store::device::{Admission, RelayUrl, SettingsError, SignIn};
use nexus_flow_store::device_join::{self, DeviceJoinError};
use nexus_flow_store::factory;
use nexus_flow_store::factory::proposal::ProposalError;
use nexus_flow_store::factory::read::ReadError;
use nexus_flow_store::genesis_text::{self, GenesisTextError};
use nexus_flow_store::goals::GoalError;
use nexus_flow_store::id::{SessionId, SpaceId};
use nexus_flow_store::member_select::{RunAs, SessionVarError};
use nexus_flow_store::members::{self, Member, MemberError, SessionRole};
use nexus_flow_store::memory::{self, CaughtUpError, Invited, SyncState};
use nexus_flow_store::memory_pairing::PairingError;
use nexus_flow_store::memory_recovery::RecoveryError;
use nexus_flow_store::memory_spaces::{self, Listed as ListedSpace};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::origin;
use nexus_flow_store::pairing_requests::PairingRequestsError;
use nexus_flow_store::repo_root::{RepoRoot, RootError};
use nexus_flow_store::requests::{self, Coordination, CoordinationError, Repository, RequestError};
use nexus_flow_store::session::{self, Ended, PairingStarted, SessionError, Started};
use nexus_flow_store::space::{DeviceKeys, InitError};
use nexus_flow_store::space_merge::MergeError;
use nexus_flow_store::status::StatusError;
use nexus_flow_store::subscribe::{self, Subscription};
use nexus_flow_store::sync::{self, SyncError, SyncStatus};
use nexus_flow_store::tickets::TicketError;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};

/// Where the device member's database and keys live.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Options {
    /// nexus-flow's data directory, which holds the database under `device/`.
    pub data: DataDir,
    /// Where the device's keys live.
    pub keys: DeviceKeys,
}

impl Options {
    /// The data directory from the environment, and the keys in the platform's key store.
    pub fn from_env() -> Result<Self, DataDirError> {
        Ok(Options {
            data: DataDir::from_env()?,
            keys: DeviceKeys::KeyStore,
        })
    }
}

/// Why an engine could not be opened.
#[derive(Debug)]
pub enum Error {
    /// The data directory could not be found from the environment.
    DataDir(DataDirError),
    /// `NXS_SESSION` names no session.
    Session(SessionVarError),
    /// The repository, its `nexus-flow.toml` or the database could not be opened, or the session
    /// is not running.
    Open(InitError),
    /// Sync did not finish: no relay is set, the timeout passed, or the relay refused changes.
    Sync(SyncError),
    /// An engine in memory did not catch up with its space: the member was removed, the relay
    /// cannot be used, or the timeout passed (NXS-398).
    CaughtUp(CaughtUpError),
    /// No `nexus-flow.toml` was found at or above the folder the factory's install was given.
    Root(RootError),
    /// Installing the factory's defaults, or writing `AGENTS.md` or `CLAUDE.md`, could not read
    /// or write a file.
    Install(InstallError),
    /// `init` could not create GENESIS: a file or git could not be read, or a file written.
    Genesis(genesis::GenesisError),
    /// A member could not be added, removed or listed.
    Member(MemberError),
    /// A decision was refused, or could not be written.
    Decision(DecisionError),
    /// The coordination space could not be created, joined, left or read.
    Coordination(CoordinationError),
    /// The local git could not give what the merge gate reads: the base or the head names no
    /// commit.
    Git(GitError),
    /// A ticket was refused, could not be written, or is not in the local copy.
    Ticket(TicketError),
    /// A goal was refused, or could not be written.
    Goal(GoalError),
    /// A request was refused, could not be written, or is not in the local copy.
    Request(RequestError),
    /// A board entry was refused, could not be written, or is not in the local copy.
    Board(BoardError),
    /// A status draft was refused, or could not be read.
    Status(StatusError),
    /// GENESIS could not be read from the repository space or written into it.
    GenesisText(GenesisTextError),
    /// A rule could not be read from the repository's factory space (RFC 0013).
    Factory(ReadError),
    /// A proposal of a change to a rule was refused, or could not be written (RFC 0013).
    FactoryProposal(ProposalError),
    /// A session could not be ended: the engine is the device's, or its member's writes would be
    /// lost.
    SessionEnd(SessionError),
    /// pm's pairing could not be completed, or a session's invitation not given: the engine is
    /// the device's, the session is not waiting to be paired or still waits, or the response is
    /// not this member's.
    Pairing(SessionError),
    /// A device could not join an account, or not be paired.
    DeviceJoin(DeviceJoinError),
    /// A second copy of the project could not be merged into the account's space, or the space
    /// named is not one to merge into (RFC 0012, "When a second copy of the project merges").
    Merge(MergeError),
    /// The account's pairing requests could not be followed, or one not be answered.
    PairingRequests(PairingRequestsError),
    /// A browser's pairing through the relay failed: a wait or request could not be opened or
    /// ended, or a waiting device could not be paired (NXS-535).
    RelayPairing(PairingError),
    /// The recovery code of an account the browser created could not be read, or a typed word
    /// did not match it (NXS-572).
    Recovery(RecoveryError),
    /// The merge gate's inputs cannot be decided on: both the comments and a verdict were given,
    /// or the reviews are not the forge's list of reviews.
    MergeGateInput(InputError),
    /// `nxs migrate` refused, or did not finish; its `code` is RFC 0008's for a refusal it names.
    /// Native only: the browser build (NXS-398) has no move.
    #[cfg(not(target_arch = "wasm32"))]
    Migrate(MigrateError),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::DataDir(e) => e.fmt(f),
            Error::Session(e) => e.fmt(f),
            Error::Open(e) => e.fmt(f),
            Error::Sync(e) => e.fmt(f),
            Error::CaughtUp(e) => e.fmt(f),
            Error::Root(e) => e.fmt(f),
            Error::Install(e) => e.fmt(f),
            Error::Genesis(e) => e.fmt(f),
            Error::Member(e) => e.fmt(f),
            Error::Decision(e) => e.fmt(f),
            Error::Coordination(e) => e.fmt(f),
            Error::Git(e) => e.fmt(f),
            Error::Ticket(e) => e.fmt(f),
            Error::Goal(e) => e.fmt(f),
            Error::Request(e) => e.fmt(f),
            Error::Board(e) => e.fmt(f),
            Error::Status(e) => e.fmt(f),
            Error::GenesisText(e) => e.fmt(f),
            Error::Factory(e) => e.fmt(f),
            Error::FactoryProposal(e) => e.fmt(f),
            Error::SessionEnd(e) | Error::Pairing(e) => e.fmt(f),
            Error::DeviceJoin(e) => e.fmt(f),
            Error::Merge(e) => e.fmt(f),
            Error::PairingRequests(e) => e.fmt(f),
            Error::RelayPairing(e) => e.fmt(f),
            Error::Recovery(e) => e.fmt(f),
            Error::MergeGateInput(e) => e.fmt(f),
            #[cfg(not(target_arch = "wasm32"))]
            Error::Migrate(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for Error {}

impl From<DataDirError> for Error {
    fn from(e: DataDirError) -> Self {
        Error::DataDir(e)
    }
}

impl From<GitError> for Error {
    fn from(e: GitError) -> Self {
        Error::Git(e)
    }
}

impl From<SessionVarError> for Error {
    fn from(e: SessionVarError) -> Self {
        Error::Session(e)
    }
}

impl From<InitError> for Error {
    fn from(e: InitError) -> Self {
        Error::Open(e)
    }
}

impl From<CaughtUpError> for Error {
    fn from(e: CaughtUpError) -> Self {
        Error::CaughtUp(e)
    }
}

impl From<SyncError> for Error {
    fn from(e: SyncError) -> Self {
        match e {
            SyncError::Open(e) => Error::Open(e),
            e => Error::Sync(e),
        }
    }
}

impl From<CoordinationError> for Error {
    fn from(e: CoordinationError) -> Self {
        Error::Coordination(e)
    }
}

impl From<MemberError> for Error {
    fn from(e: MemberError) -> Self {
        Error::Member(e)
    }
}

impl From<DecisionError> for Error {
    fn from(e: DecisionError) -> Self {
        Error::Decision(e)
    }
}

impl From<SessionError> for Error {
    fn from(e: SessionError) -> Self {
        match e {
            SessionError::Open(e) => Error::Open(e),
            e => Error::SessionEnd(e),
        }
    }
}

impl From<PairingRequestsError> for Error {
    fn from(e: PairingRequestsError) -> Self {
        match e {
            PairingRequestsError::Sync(e) => Error::from(e),
            e => Error::PairingRequests(e),
        }
    }
}

impl From<PairingError> for Error {
    fn from(e: PairingError) -> Self {
        Error::RelayPairing(e)
    }
}

impl From<RecoveryError> for Error {
    fn from(e: RecoveryError) -> Self {
        Error::Recovery(e)
    }
}

impl From<MergeError> for Error {
    fn from(e: MergeError) -> Self {
        Error::Merge(e)
    }
}

impl From<DeviceJoinError> for Error {
    fn from(e: DeviceJoinError) -> Self {
        match e {
            DeviceJoinError::Open(e) => Error::Open(e),
            e => Error::DeviceJoin(e),
        }
    }
}

impl From<TicketError> for Error {
    fn from(e: TicketError) -> Self {
        Error::Ticket(e)
    }
}

impl From<GoalError> for Error {
    fn from(e: GoalError) -> Self {
        Error::Goal(e)
    }
}

impl From<BoardError> for Error {
    fn from(e: BoardError) -> Self {
        Error::Board(e)
    }
}

impl From<RequestError> for Error {
    fn from(e: RequestError) -> Self {
        Error::Request(e)
    }
}

impl From<ProposalError> for Error {
    fn from(e: ProposalError) -> Self {
        Error::FactoryProposal(e)
    }
}

impl From<ReadError> for Error {
    fn from(e: ReadError) -> Self {
        Error::Factory(e)
    }
}

impl From<GenesisTextError> for Error {
    fn from(e: GenesisTextError) -> Self {
        Error::GenesisText(e)
    }
}

impl From<StatusError> for Error {
    fn from(e: StatusError) -> Self {
        Error::Status(e)
    }
}

impl From<SettingsError> for Error {
    fn from(e: SettingsError) -> Self {
        Error::Open(InitError::Settings(e))
    }
}

/// Sets the relay the device's database syncs through, in the data directory `options` names;
/// it is never written into `nexus-flow.toml`. An engine opened afterwards syncs through it.
pub fn set_relay(options: &Options, relay: &RelayUrl) -> Result<(), Error> {
    Ok(sync::set_relay(&options.data, relay)?)
}

/// Records the device's sign-in to manufakt.io at `stage` in the data directory `options` names.
/// Its relay is then the stage's, which an engine reaches only through [`Engine::with_relay`]:
/// the fixed relay is cleared, so a plain open connects to no relay.
pub fn set_manufaktio(options: &Options, stage: &str) -> Result<(), Error> {
    Ok(sync::set_manufaktio(&options.data, stage)?)
}

/// The repository root at or above `dir`; `None` where no `nexus-flow.toml` is found.
fn found(dir: &Path) -> Result<Option<RepoRoot>, Error> {
    match RepoRoot::find(dir) {
        Ok(root) => Ok(Some(root)),
        Err(nexus_flow_store::repo_root::RootError::NotFound { .. }) => Ok(None),
        Err(e) => Err(Error::Root(e)),
    }
}

/// The manufakt.io stage the `nexus-flow.toml` of the repository at or above `dir` names in
/// `[sync] stage`; `None` when it names none, or no `nexus-flow.toml` is found (RFC 0012, "Where
/// the choice is stored").
pub fn repository_stage(dir: &Path) -> Result<Option<String>, Error> {
    let Some(root) = found(dir)? else {
        return Ok(None);
    };
    let config = nexus_flow_store::config::Config::read(&root).map_err(InitError::from)?;
    Ok(config.stage)
}

/// The repository space the `nexus-flow.toml` of the repository at or above `dir` names; `None`
/// when no `nexus-flow.toml` is found from `dir` upward, a checkout `nxs sync` finds or creates
/// the space for (RFC 0012, "The space, found or created").
pub fn repository_space(dir: &Path) -> Result<Option<String>, Error> {
    let root = match RepoRoot::find(dir) {
        Ok(root) => root,
        Err(RootError::NotFound { .. }) => return Ok(None),
        Err(e) => return Err(Error::Root(e)),
    };
    let config = nexus_flow_store::config::Config::read(&root).map_err(InitError::from)?;
    Ok(Some(config.repository))
}

/// The account identity the `nexus-flow.toml` of the repository at or above `dir` names in
/// `[sync] account`, which an agent session seals its pairing request to; `None` when it names
/// none, or no `nexus-flow.toml` is found (NXS-575).
pub fn repository_account(dir: &Path) -> Result<Option<String>, Error> {
    let Some(root) = found(dir)? else {
        return Ok(None);
    };
    let config = nexus_flow_store::config::Config::read(&root).map_err(InitError::from)?;
    Ok(config.account)
}

/// The origin the git remote `origin` of the checkout at `dir` gives, cut into host, org and repo
/// (RFC 0012, "The parts"); `None` without git, without that remote, or for a URL that names no
/// host and path, such as a local path.
pub fn checkout_origin(dir: &Path) -> Option<crate::RepositoryOrigin> {
    nexus_flow_store::origin::of_checkout(dir)
}

/// Writes `[sync] stage = <stage>` into the `nexus-flow.toml` of the repository at or above `dir`
/// when it names no stage yet, and never overwrites one; whether it wrote.
pub fn write_repository_stage(dir: &Path, stage: &str) -> Result<bool, Error> {
    let root = RepoRoot::find(dir).map_err(Error::Root)?;
    Ok(nexus_flow_store::config::Config::write_stage(&root, stage).map_err(InitError::from)?)
}

/// What [`write_repository_account`] found and did (NXS-588).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepositoryAccount {
    /// `nexus-flow.toml` named no account, and now names the one this device is in.
    Written,
    /// `nexus-flow.toml` names the account this device is in already; nothing changed.
    Same,
    /// `nexus-flow.toml` names another account than the one this device is in; nothing changed.
    Other,
    /// This device is in no account yet; nothing changed.
    NoAccount,
}

/// Writes `[sync] account` into the `nexus-flow.toml` of the repository at or above `dir` as the
/// identity of the account the device's own database holds, in the data directory and with the
/// keys `options` names, when the file names no account yet; it never overwrites one (NXS-588).
/// It opens the database off the network and never creates one.
pub async fn write_repository_account(
    dir: &Path,
    options: Options,
) -> Result<RepositoryAccount, Error> {
    let root = RepoRoot::find(dir).map_err(Error::Root)?;
    let Some(account) = nexus_flow_store::device_account::identity(&options.data, options.keys)
        .await
        .map_err(Error::Open)?
    else {
        return Ok(RepositoryAccount::NoAccount);
    };
    let written = nexus_flow_store::config::Config::write_account(&root, &account)
        .map_err(InitError::from)?;
    Ok(match written {
        AccountWrite::Written => RepositoryAccount::Written,
        AccountWrite::Same => RepositoryAccount::Same,
        AccountWrite::Other => RepositoryAccount::Other,
    })
}

/// Removes the device's sign-in to manufakt.io from the data directory `options` names.
pub fn clear_manufaktio(options: &Options) -> Result<(), Error> {
    Ok(sync::clear_manufaktio(&options.data)?)
}

/// Records what a renewal of the device's relay token found, in the data directory `options`
/// names, so `Engine::sync_status` reports it without the network.
pub fn record_sign_in(options: &Options, sign_in: SignIn) -> Result<(), Error> {
    Ok(sync::record_sign_in(&options.data, sign_in)?)
}

/// Records how the device's last call of manufakt.io's `relayApi.admission` ended, in a file of
/// its own in the data directory `options` names, so `Engine::sync_status` reports it without the
/// network; best effort, a write that fails is dropped (NXS-502).
pub fn record_admission(options: &Options, admission: Admission) {
    sync::record_admission(&options.data, admission)
}

/// Records how the running session `session`'s last call of `relayApi.admission` ended, in its
/// folder in the data directory `options` names, as [`record_admission`] does for the device. A
/// session that is not running is refused.
pub fn record_session_admission(
    options: &Options,
    session: &SessionId,
    admission: Admission,
) -> Result<(), Error> {
    Ok(sync::record_session_admission(
        &options.data,
        session,
        admission,
    )?)
}

/// Records what a renewal of the running session `session`'s relay token found, in its folder in
/// the data directory `options` names, so `Engine::sync_status` reports it as the session's
/// `sign_in` without the network (RFC 0011, "Reaching manufakt.io's relay"). A session that is not
/// signed in to manufakt.io keeps its settings as they are; one that is not running is refused.
pub fn record_session_sign_in(
    options: &Options,
    session: &SessionId,
    sign_in: SignIn,
) -> Result<(), Error> {
    Ok(sync::record_session_sign_in(
        &options.data,
        session,
        sign_in,
    )?)
}

/// Sets the relay the running session `session`'s member syncs through, in its folder in the data
/// directory `options` names; the device's relay is left alone. A relay other than the one it had
/// leaves the session with no sign-in to manufakt.io. An engine opened on the session
/// afterwards syncs through it. A session that is not running is refused, naming it, and nothing
/// is written.
pub fn set_session_relay(
    options: &Options,
    session: &SessionId,
    relay: &RelayUrl,
) -> Result<(), Error> {
    Ok(sync::set_session_relay(&options.data, session, relay)?)
}

/// Records the running session `session`'s sign-in to manufakt.io at `stage`, in its folder in the
/// data directory `options` names: its relay becomes `relay`, the stage's, and its sign-in ends at
/// `signed_in_until`, in seconds since the Unix epoch (RFC 0011, "Signing in with a device code").
/// A session that is not running is refused, naming it, and nothing is written.
pub fn set_session_manufaktio(
    options: &Options,
    session: &SessionId,
    stage: &str,
    relay: &RelayUrl,
    signed_in_until: u64,
) -> Result<(), Error> {
    Ok(sync::set_session_manufaktio(
        &options.data,
        session,
        stage,
        relay,
        signed_in_until,
    )?)
}

/// Removes the running session `session`'s sign-in to manufakt.io from its folder in the data
/// directory `options` names; its relay is kept. A session that is not running is refused.
pub fn clear_session_manufaktio(options: &Options, session: &SessionId) -> Result<(), Error> {
    Ok(sync::clear_session_manufaktio(&options.data, session)?)
}

/// Sets the relay of the member a command runs as, as [`Engine::open`] selects it: the session's
/// when `NXS_SESSION` names one, with [`set_session_relay`], otherwise the device's, with
/// [`set_relay`], in the data directory from the environment.
pub fn set_relay_from_env(relay: &RelayUrl) -> Result<(), Error> {
    let (options, run_as) = from_env()?;
    match run_as {
        RunAs::Session(session) => set_session_relay(&options, &session, relay),
        RunAs::Device(_) => set_relay(&options, relay),
    }
}

/// A member's database, open on the spaces a caller reads.
#[derive(Debug)]
pub struct Engine {
    pub(crate) opened: Opened,
    /// The data directory, which an engine in memory has not.
    pub(crate) data: Option<DataDir>,
}

impl Engine {
    /// Opens the database of the member a command runs as and the spaces `nexus-flow.toml`
    /// names, for the repository at or above `repository`.
    pub async fn open(repository: &Path) -> Result<Self, Error> {
        let (options, run_as) = from_env()?;
        let opened = opened::repository_as(repository, &options.data, run_as).await?;
        Ok(Engine::new(opened, options))
    }

    /// Opens the database of the member a command runs as on no space and without a checkout:
    /// pm's session in a checkout whose `nexus-flow.toml` names no space yet, which pairs before
    /// manufakt.io's page creates or picks the repository space (RFC 0012, "A cloud session starts
    /// a project").
    pub async fn open_member() -> Result<Self, Error> {
        let (options, run_as) = from_env()?;
        let opened = opened::member_only(&options.data, run_as).await?;
        Ok(Engine::new(opened, options))
    }

    /// [`Engine::open`] as the device's member, with the data directory and keys `options`
    /// names.
    pub async fn open_with(repository: &Path, options: Options) -> Result<Self, Error> {
        let opened = opened::repository(repository, &options.data, options.keys.clone()).await?;
        Ok(Engine::new(opened, options))
    }

    /// Opens the database of the member a command runs as on the space `space`, for a caller
    /// without a checkout; "on main" is then `null`. With `git`, "on main" is read from that
    /// repository's checkout.
    pub async fn open_space(space: SpaceId, git: Option<&Path>) -> Result<Self, Error> {
        let (options, run_as) = from_env()?;
        let opened = opened::space_as(space, git, &options.data, run_as).await?;
        Ok(Engine::new(opened, options))
    }

    /// [`Engine::open_space`] as the device's member, with the data directory and keys `options`
    /// names.
    pub async fn open_space_with(
        space: SpaceId,
        git: Option<&Path>,
        options: Options,
    ) -> Result<Self, Error> {
        let opened = opened::space(space, git, &options.data, options.keys.clone()).await?;
        Ok(Engine::new(opened, options))
    }

    /// The same engine, opened on the running session `session`'s member database: the same
    /// spaces, and the same checkout. A session that is not running fails, and nothing is
    /// created.
    pub async fn as_session(self, session: SessionId) -> Result<Self, Error> {
        let data = self.data.ok_or_else(|| InitError::Database {
            message: "a database in memory runs as no session".to_owned(),
        })?;
        let opened = self.opened.as_session(&data, session).await?;
        Ok(Engine {
            opened,
            data: Some(data),
        })
    }

    /// Opens a member database in memory, for a browser, where the browser is the device
    /// (NXS-398): a fresh member and account whose keys live in memory only and go with the
    /// engine, no data directory and no checkout, so "on main" is `null`. It syncs through the
    /// token-gated relay `url` gives before each connect, with a fresh token in its query string,
    /// once [`Engine::caught_up`] first asks it to; it writes nothing, so it fetches no admission.
    /// A person adds it with `nxs member add <invitation> --role app --fingerprint <fingerprint>`,
    /// from [`Engine::invitation`].
    pub async fn open_in_memory<U, UF>(url: U) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        Engine::open_in_memory_with(url, no_admission).await
    }

    /// Opens a member database in memory as [`Engine::open_in_memory`] does, with `admission`
    /// as the function the SDK fetches an admission for the account's identity with, when the
    /// relay refuses the genesis of a space the database created (NXS-607): the repository space
    /// [`Engine::create_repository_space`] creates is admitted at its next sync. Where it gives
    /// none, that sync ends in [`CaughtUpError::NotAdmitted`](crate::CaughtUpError).
    pub async fn open_in_memory_with<U, UF, A, AF>(url: U, admission: A) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
        A: Fn(String) -> AF + Send + Sync + 'static,
        AF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        let opened = memory::open(TokenRelay::new(url, admission)).await?;
        Ok(Engine { opened, data: None })
    }

    /// Opens the database `name` in this browser (NXS-522), for manufakt.io's web app: on OPFS,
    /// with its keys in IndexedDB under the same name, so a reload opens the same member, with
    /// the spaces it holds and their tickets, and needs no new pairing. A name not opened before
    /// is a new database with a fresh member and account, which a person adds as
    /// [`Engine::open_in_memory`]'s. It reopens a database of either kind (NXS-579): one it made,
    /// and one [`Engine::open_browser_for_pairing`] made, paired or still waiting, which creates
    /// no account space of its own. It syncs as [`Engine::open_in_memory`] does, through the
    /// relay `url` gives. NoCentralDB opens it in a Dedicated Worker, in one tab of the origin at
    /// a time, and refuses a name of other than 1 to 64 of `a`-`z`, `0`-`9`, `-` and `_`; a
    /// browser without OPFS, storage another tab holds and files the browser dropped are each
    /// [`InitError::Storage`] with its [`StorageReason`](crate::StorageReason), and nothing falls
    /// back to memory. Dropping the engine gives the storage back.
    #[cfg(target_arch = "wasm32")]
    pub async fn open_browser<U, UF>(name: &str, url: U) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        Engine::open_browser_with(name, url, no_admission).await
    }

    /// Opens the database `name` in this browser as [`Engine::open_browser`] does, with
    /// `admission` as the function the SDK fetches an admission with, as
    /// [`Engine::open_in_memory_with`] takes it (NXS-607).
    #[cfg(target_arch = "wasm32")]
    pub async fn open_browser_with<U, UF, A, AF>(
        name: &str,
        url: U,
        admission: A,
    ) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
        A: Fn(String) -> AF + Send + Sync + 'static,
        AF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        let opened = memory::open_browser(name, TokenRelay::new(url, admission)).await?;
        Ok(Engine { opened, data: None })
    }

    /// The invitation of the engine's member and its account's fingerprint, which a person passes
    /// to `nxs member add --fingerprint` together.
    pub async fn invitation(&self) -> Invited {
        memory::invitation(&self.opened).await
    }

    /// The spaces the engine's database holds that a page reads (NXS-522), in the order of their
    /// ids: those of nexus-flow's model its member is a member of. Its own account space is not
    /// listed, nor a space it is still joining or was removed from.
    pub async fn spaces(&self) -> Result<Vec<SpaceId>, Error> {
        Ok(memory::spaces(&self.opened).await?)
    }

    /// Opens the space `space` by id, syncs, and waits until the space is held and nothing of it
    /// is behind; it waits for the membership to arrive first. With `timeout`, a wait that
    /// outlasts it fails with what is still behind. The reads answer from the first space an
    /// engine in memory opened, until [`Engine::read_space`] names another.
    pub async fn caught_up(
        &mut self,
        space: SpaceId,
        timeout: Option<Duration>,
    ) -> Result<(), Error> {
        Ok(memory::caught_up(&mut self.opened, space, timeout).await?)
    }

    /// Drops the relay connection, or the attempt in progress, and connects at once (NXS-667),
    /// for a page whose tab became visible again or whose network returned. The database stays
    /// open, and a wait that runs keeps waiting on the new connection. Before the first sync it
    /// connects nothing: the first sync connects.
    pub async fn reconnect(&self) {
        memory::reconnect(&self.opened).await
    }

    /// The relay connection, the member's own changes the relay has not confirmed and the SDK's
    /// sync error, for the whole database (NXS-667). [`Engine::caught_up`] and
    /// [`Engine::all_caught_up`] do not wait for the member's own changes; `unconfirmed` says
    /// whether they reached the relay.
    pub fn sync_state(&self) -> SyncState {
        memory::sync_state(&self.opened)
    }

    /// Syncs until every space the engine's database holds that a page reads is caught up
    /// (NXS-551): once it is connected, so the relay told it every space of its member, no space
    /// is still being joined and none is behind. A space the member was removed from is not
    /// waited for. With `timeout`, a wait that outlasts it fails with the spaces still behind.
    pub async fn all_caught_up(&mut self, timeout: Option<Duration>) -> Result<(), Error> {
        Ok(memory_spaces::all_caught_up(&mut self.opened, timeout).await?)
    }

    /// Makes the reads answer from the space `space`, by id (NXS-551): the tickets, the members
    /// and every other read of the repository space. A space the database does not hold reads as
    /// not held.
    pub async fn read_space(&mut self, space: SpaceId) -> Result<(), Error> {
        Ok(memory_spaces::read_from(&mut self.opened, space).await?)
    }

    /// The spaces [`Engine::spaces`] lists, each with its kind and, for a repository space, the
    /// name a coordination space the database holds records for it (NXS-551).
    /// The origin of the repository space's repository, as host, org and repo, from the local
    /// copy (RFC 0012, "The repository's origin in the space"); `None` when the space holds none.
    /// It works without a checkout.
    pub async fn origin(&self) -> Result<Option<crate::RepositoryOrigin>, Error> {
        origin::read(&self.opened)
            .await
            .map_err(|e| Error::Open(InitError::from(e)))
    }

    pub async fn listed_spaces(&self) -> Result<Vec<ListedSpace>, Error> {
        Ok(memory_spaces::listed(&self.opened).await?)
    }

    /// The same engine, syncing through a token-gated relay (RFC 0001, "The library seam",
    /// "Sync"): `url` gives the relay's URL with a fresh token before each connect, and
    /// `admission` fetches an admission for the account's identity when the relay refuses a
    /// space's genesis. Both go to the SDK as `OpenOptions::relay_with` and
    /// `OpenOptions::admission`. A `url` that answers [`RelayError::SignInRequired`] makes
    /// [`Engine::sync`] fail at once with `SyncError::SignInRequired`, and one that answers
    /// [`RelayError::KeyStore`] with `SyncError::KeyStore`, and one that answers
    /// [`RelayError::KeyStoreAccessDenied`] with `SyncError::KeyStoreAccessDenied`, each with the
    /// reason it gave; one that answers [`RelayError::Unavailable`] is called again after the
    /// SDK's backoff.
    pub async fn with_relay<U, UF, A, AF>(self, url: U, admission: A) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
        A: Fn(String) -> AF + Send + Sync + 'static,
        AF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        let opened = self
            .opened
            .with_relay(TokenRelay::new(url, admission))
            .await?;
        Ok(Engine {
            opened,
            data: self.data,
        })
    }

    /// Adds the member of `invitation` with the role `role`, the ticket `ticket` it was started
    /// on, written `<space id>/<object id>`, and the ticket tag `tag`, or a free one when it is
    /// `None`: to the repository space, and to the coordination space unless it is a role session
    /// or the migration member, each with its `spaceMember` record. A role that names a role
    /// file, a role session's, also gets an ad-hoc space of its own in the same call: this member
    /// creates it, is its admin, adds the session there as a reader and writes the same record
    /// there (RFC 0001, "Roles in a space"; NXS-342). Returns it as
    /// [`Engine::members`] lists it. A role other than the frame's own (`owner`, `developer`,
    /// `app`, `migration`) must name a file `factory/roles/<role>.md` in the checkout (RFC 0006,
    /// "The factory's files"), so an engine without a checkout adds only those. Only an admin of
    /// those spaces adds, and a refusal changes nothing. `fingerprint` is the invitation's account
    /// fingerprint as a person compared it (RFC 0001, "Adding another developer's device"): a
    /// member of an account this device does not know is added only with it, and one that does
    /// not match the invitation's is refused. A member already in the repository space with
    /// `role` is added to the spaces it belongs in and is missing from, such as a coordination
    /// space joined after pm was added, with its tag and no second record (NXS-652); with
    /// another role it is refused.
    pub async fn member_add(
        &self,
        invitation: &str,
        role: &str,
        ticket: Option<&str>,
        tag: Option<&str>,
        fingerprint: Option<&str>,
    ) -> Result<Member, Error> {
        Ok(members::add(&self.opened, invitation, role, ticket, tag, fingerprint).await?)
    }

    /// Removes the member `member`, by its id, from every open space it is a member of and from
    /// every ad-hoc space this member gave it, and returns it as it was listed. Its role record stays. Only an admin removes.
    pub async fn member_remove(&self, member: &str) -> Result<Member, Error> {
        Ok(members::remove(&self.opened, member).await?)
    }

    /// Gives the member `member`, by its id, the ticket tag `tag` in every open space it is a
    /// member of, and returns it as [`Engine::members`] lists it (RFC 0002, "Two members with one
    /// tag"). The keys it already wrote keep their tag. Only an admin retags, and a tag a current
    /// member holds is refused.
    pub async fn member_retag(&self, member: &str, tag: &str) -> Result<Member, Error> {
        Ok(members::retag(&self.opened, member, tag).await?)
    }

    /// Answers the pairing request `request` of a pm session with the account of the device
    /// this engine runs as, pairing pm into it as an agent, and returns the response pm completes
    /// its pairing with (RFC 0001, "Starting pm"). pm joins no space by it. Only a member that
    /// holds the account key pairs: an agent or a session is refused.
    pub async fn member_pair(&self, request: &str) -> Result<String, Error> {
        Ok(members::pair(&self.opened, request).await?)
    }

    /// The identity of the account this engine's member belongs to, as a relay's allowlist names
    /// it: 64 lowercase hex digits, the `account_identity` [`Engine::members`] names on this
    /// account's rows. `None` for a member that holds no account. It reads no space and needs no
    /// sync, so a device paired a moment ago already has it (NXS-308).
    pub fn account_identity(&self) -> Option<String> {
        members::account_identity(&self.opened)
    }

    /// The id of the member this engine runs as, 64 hex digits, by which a device picks this
    /// member's pairing request among the open ones (`IncomingPairing.memberId`); pm's session
    /// waiting to be paired has it already (RFC 0012, "The session's link").
    pub fn member_id(&self) -> String {
        members::member_id(&self.opened)
    }

    /// The current members of the repository space, in member-id order, with their role records.
    pub async fn members(&self) -> Result<Vec<Member>, Error> {
        Ok(members::list(&self.opened).await?)
    }

    /// Creates a coordination space with this member as its first admin, writes the record of
    /// the checkout's repository, named `name` or by the git remote `origin`, and names the space
    /// in `nexus-flow.toml` (RFC 0009, "Creating it"). A file that already names a coordination
    /// space is refused, and nothing is created.
    pub async fn coordination_create(&mut self, name: Option<&str>) -> Result<Coordination, Error> {
        Ok(requests::create(&mut self.opened, name).await?)
    }

    /// Joins the coordination space `space`, which this database must hold: writes the record of
    /// the checkout's repository, or clears `left` on it and renames it to `name`, and names the
    /// space in `nexus-flow.toml` (RFC 0009, "Joining"). A name another repository's record holds,
    /// another coordination space and the repository's own space are refused, and nothing is
    /// written.
    pub async fn coordination_join(
        &mut self,
        space: SpaceId,
        name: Option<&str>,
    ) -> Result<Coordination, Error> {
        Ok(requests::join(&mut self.opened, space, name).await?)
    }

    /// Leaves the coordination space `nexus-flow.toml` names: sets `left` on the repository's
    /// record, which is never deleted, and takes the space out of the file (RFC 0009, "Leaving").
    pub async fn coordination_leave(&mut self) -> Result<Coordination, Error> {
        Ok(requests::leave(&mut self.opened).await?)
    }

    /// The repository records of the open coordination space, in name order, as the local copy
    /// holds them.
    pub async fn repositories(&self) -> Result<Vec<Repository>, Error> {
        Ok(requests::list(&self.opened).await?)
    }

    /// Writes `decision` into the repository space with its topics, subjects and supersessions,
    /// as one change, after the checks of RFC 0003, "Writing a decision", and returns it in full.
    /// A refusal names its problem and writes nothing. A handle taken already is written all the
    /// same: [`Engine::decisions_with_handle`] then finds more than this decision.
    pub async fn decision_add(&self, decision: NewDecision) -> Result<Decision, Error> {
        Ok(decisions::add(&self.opened, decision).await?)
    }

    /// The object ids of every decision of the repository space with the handle `handle`, as the
    /// local copy holds them.
    pub async fn decisions_with_handle(&self, handle: &str) -> Result<Vec<String>, Error> {
        Ok(decisions::with_handle(&self.opened, handle).await?)
    }

    /// The index lines of the decisions `filter` selects, with their derived state, oldest first
    /// and the same day by handle: `nxs decision list`.
    pub async fn decisions(
        &self,
        filter: &DecisionFilter,
    ) -> Result<Vec<DecisionIndexLine>, Error> {
        Ok(decisions::list(&self.opened, filter).await?)
    }

    /// The same decisions in full: `nxs decision list --full`.
    pub async fn decisions_full(&self, filter: &DecisionFilter) -> Result<Vec<Decision>, Error> {
        Ok(decisions::list_full(&self.opened, filter).await?)
    }

    /// The index lines of the decisions in force, oldest first: what `nxs prime` prints as its
    /// decisions part, the same lines as `nxs decision list --current`. With `topics`, only those
    /// with one of them or with the topic `all`, which no role's topics can hide (RFC 0003, "`nxs
    /// prime`"), in the same order. It reads the local copy only.
    pub async fn rules_in_force(&self, topics: &[String]) -> Result<Vec<DecisionIndexLine>, Error> {
        let current = DecisionFilter {
            current: true,
            ..DecisionFilter::default()
        };
        let mut rules = self.decisions(&current).await?;
        if topics.is_empty() {
            return Ok(rules);
        }
        let mut chosen = BTreeSet::new();
        for topic in topics.iter().map(String::as_str).chain(["all"]) {
            let filter = DecisionFilter {
                topic: Some(topic.to_owned()),
                ..current.clone()
            };
            chosen.extend(self.decisions(&filter).await?.into_iter().map(|l| l.id));
        }
        rules.retain(|line| chosen.contains(&line.id));
        Ok(rules)
    }

    /// The role block of `nxs prime` (RFC 0003, "`nxs prime`"): run as a session, the role its
    /// role record in its ad-hoc space gives it, where it is a reader, never the copy in the
    /// repository space (NXS-342), the ticket the record names and that ticket's key when the
    /// local copy holds it. The record is the only source of the role and the ticket. `None`, not
    /// an error, for the device's member, a session without such a record and a record without a
    /// role. With a role, it reads the role's text where `nxs prime` reads the rules (RFC 0013,
    /// "`nxs prime`"): the factory space's role when this member holds that space and it holds a
    /// FACTORY, else the role file `factory/roles/<role>.md` in the working tree. Its `prime`
    /// block is `prime` when it is valid, and `role_error` when the role is missing or the block
    /// invalid. It reads the local copy and at most that one file.
    pub async fn session_role(&self) -> Result<Option<SessionRole>, Error> {
        Ok(members::session_role(&self.opened).await?)
    }

    /// One decision by handle or object id, in full: `nxs decision show`. A handle that names
    /// several decisions is an error that lists their object ids.
    pub async fn decision(&self, key: &DecisionKey) -> Result<Decision, Error> {
        Ok(decisions::show(&self.opened, key).await?)
    }

    /// A stream of changes to the whole local database, from now on, for a view that redraws
    /// (RFC 0001, "The library seam", R3): every space the member's database holds, not only
    /// the spaces this engine opened. Each [`Change`](crate::Change) names its space, so a view
    /// of one space filters by it, and its origin: this member's own write or one sync brought.
    /// One change per fold, bursts coalesced. It never touches the network; a change sync
    /// brings arrives once it is in the local database. Dropping it stops it.
    pub fn subscribe(&self) -> Subscription {
        subscribe::subscribe(&self.opened)
    }

    /// Lets go of the database's write lock (NXS-668, `write_lock`): the process opens for
    /// reading from here on, and the engine's own handle takes no write, so that other processes
    /// that write need not wait while it stays open to sync. [`Engine::sync`] then writes on a
    /// fresh handle under the lock.
    #[cfg(not(target_arch = "wasm32"))]
    pub fn stop_writing(&mut self) {
        write_lock::stop_writing();
        self.opened.let_go();
    }

    /// Waits until nothing in the open spaces is behind or unconfirmed, and reports the sync
    /// state. With `timeout`, a wait that outlasts it fails with what is still behind. Without a
    /// relay it fails at once: there is nothing to sync with.
    ///
    /// On a device's engine, once nothing is behind, it writes the device's own role record in
    /// each open space that holds none of it, or one without a role (NXS-451, NXS-647), and waits
    /// again for what it wrote. Then a device that administers an open repository or coordination
    /// space without a factory space creates one and waits again.
    ///
    /// On an engine with a checkout, once nothing is behind, it runs the step from git into the
    /// space that `nxs genesis copy` runs (RFC 0004, "When it is written"), so it merges onto the
    /// newest body it can see, and waits again for what the step wrote; the status carries the
    /// step's report, or its error, which fails no sync.
    ///
    /// In a process that opened for reading (NXS-668, `write_lock`), as `nxs sync` does once it
    /// set up and waits, it writes none of this on its own handle: it opens a fresh handle under
    /// the database's write lock, writes there, closes it and lets go of the lock, then opens its
    /// own handle again and waits for what it wrote. It does so on its first sync and then at most
    /// once a minute; the status carries the GENESIS step's report only from a sync that ran it.
    pub async fn sync(&mut self, timeout: Option<Duration>) -> Result<SyncStatus, Error> {
        let mut status = sync::wait(&mut self.opened, timeout).await?;
        #[cfg(not(target_arch = "wasm32"))]
        if write_lock::is_enabled() && write_lock::is_reading() {
            if !fresh_due() {
                return Ok(status);
            }
            let Ok(Some((fresh, held))) = self.opened.fresh().await else {
                // Another writer holds the lock, or the database cannot be opened again: a later
                // sync tries again.
                return Ok(status);
            };
            let done = housekeeping(&fresh).await;
            drop(fresh);
            drop(held);
            if done.wrote {
                self.opened.reopen().await?;
                status = sync::wait(&mut self.opened, timeout).await?;
            }
            status.genesis = done.genesis;
            return Ok(status);
        }
        // A device writes its own records in the spaces it holds that have none of it, with the
        // role another device of its account holds there (NXS-451): the setup's step may never
        // have reached a space, so every sync does it again (NXS-647). A failure fails no sync,
        // and a later sync tries again.
        if own_records(&self.opened).await {
            status = sync::wait(&mut self.opened, timeout).await?;
        }
        // An admin device gives an open space created before factory spaces existed its factory
        // space (RFC 0013, "The factory space", **Creating it.**), once its own role record is
        // there; a failure fails no sync, and a later sync tries again.
        if factory::space::ensure(&self.opened).await.unwrap_or(0) > 0 {
            status = sync::wait(&mut self.opened, timeout).await?;
        }
        if self.opened.checkout().is_none() {
            return Ok(status);
        }
        let (wrote, copied) = genesis_and_origin(&self.opened).await;
        if wrote {
            status = sync::wait(&mut self.opened, timeout).await?;
        }
        status.genesis = Some(copied);
        Ok(status)
    }

    /// The sync state of the member a command runs as, for the repository at or above
    /// `repository`, read from the local database: it opens the database off the network. Like
    /// [`Engine::open`], it runs as the session `NXS_SESSION` names, otherwise as the device.
    pub async fn sync_status(repository: &Path) -> Result<SyncStatus, Error> {
        let (options, run_as) = from_env()?;
        Ok(sync::status_as(repository, &options.data, run_as).await?)
    }

    /// The sync state of the device's database, as [`Engine::sync_status`] reads it, with the data
    /// directory and keys `options` names.
    pub async fn sync_status_with(
        repository: &Path,
        options: Options,
    ) -> Result<SyncStatus, Error> {
        Ok(sync::status(repository, &options.data, options.keys).await?)
    }

    /// Installs the factory's shipped defaults into the repository's factory space, and the merge
    /// gate's workflow into `.github/workflows/` of the checkout at or above `repository` when one
    /// is given, and reports each part's and the workflow's state (RFC 0013, "Installing the
    /// shipped defaults"). A missing part gets the current default; with `update`, an earlier
    /// default is replaced by it. A team's text and a retired role are never touched. It writes
    /// into the factory space, so it runs on a person's device only, and refuses a session with
    /// `factory_change_needs_a_person`.
    pub async fn factory_install(
        &self,
        repository: Option<&Path>,
        update: bool,
    ) -> Result<space_install::Report, Error> {
        let root = match repository {
            Some(repository) => Some(RepoRoot::find(repository).map_err(Error::Root)?),
            None => None,
        };
        space_install::install(
            &self.opened,
            &Defaults::embedded(),
            root.as_ref().map(RepoRoot::path),
            update,
        )
        .await
    }

    /// The state each shipped part has in the factory space, as [`Engine::factory_install`]
    /// without `update` would report it, without writing: for a page that shows them. A session
    /// may read it too.
    pub async fn factory_install_states(&self) -> Result<Vec<space_install::PartReport>, Error> {
        space_install::states(&self.opened, &Defaults::embedded()).await
    }

    /// Imports the checkout's `factory/` from its base branch, or from `base`, into the
    /// repository's factory space, or with `check` only compares it: `nxs factory import`
    /// (RFC 0013, "Migration"). A part holding a default this build or an earlier one shipped
    /// gets the file's text; a team's other text gets a proposal. Writing runs on a person's
    /// device only; the check runs on any member's that reads the factory space. The decision
    /// files are mapped as `nxs migrate` maps them, so it is native only, as the move is.
    #[cfg(not(target_arch = "wasm32"))]
    pub async fn factory_import(
        &self,
        base: Option<&str>,
        check: bool,
        skip: &[String],
    ) -> Result<factory::import::Report, Error> {
        let defaults = Defaults::embedded();
        let shipped = defaults.shipped();
        let is_shipped = |target: &factory::text::Target, markdown: &str| {
            let bytes = factory::text::unfenced(markdown, target.fence());
            matches!(
                shipped.state(&target.file(), Some(bytes.as_bytes()), false),
                Some(
                    crate::install::shipped::State::Current
                        | crate::install::shipped::State::OlderDefault
                )
            )
        };
        let (root, commit) = factory::import::commit(&self.opened, base)?;
        let skipped = |path: &str| {
            skip.iter()
                .any(|s| s.strip_prefix("factory/").unwrap_or(s) == path)
        };
        let mut plan = match nexus_flow_migrate::decision_files::plan_import(&root, &commit) {
            Ok(plan) => plan,
            Err(ImportRefused::Files(files)) => {
                return Err(ProposalError::ImportRefused { files }.into())
            }
            Err(ImportRefused::NoGit) => {
                return Err(ProposalError::ImportBaseMissing { base: commit }.into())
            }
        };
        plan.decisions
            .retain(|d| !skipped(d.path.strip_prefix("factory/").unwrap_or(&d.path)));
        let request = factory::import::Request {
            base: Some(&commit),
            check,
            skip,
        };
        let report = factory::import::import(&self.opened, request, &is_shipped).await?;
        let decisions =
            nexus_flow_migrate::decision_files::write_import(&self.opened, &plan, !check)
                .await
                .map_err(|e| ProposalError::Database {
                    message: e.to_string(),
                })?;
        Ok(with_decisions(report, &decisions))
    }

    /// The release notes of `version`, or of the installed version without one, from the notes
    /// embedded in this build (NXS-415). It touches no file and opens no database.
    pub fn release_notes(
        version: Option<&str>,
    ) -> Result<release_notes::ReleaseNotes, release_notes::ReleaseNotesError> {
        Self::release_notes_in(&release_notes::Notes::embedded(), version)
    }

    /// [`Engine::release_notes`], from `notes` instead of the embedded ones.
    pub fn release_notes_in(
        notes: &release_notes::Notes,
        version: Option<&str>,
    ) -> Result<release_notes::ReleaseNotes, release_notes::ReleaseNotesError> {
        release_notes::lookup(notes, version.unwrap_or(release_notes::INSTALLED))
    }

    /// Writes `factory/GENESIS.md` from the template for the repository at or above
    /// `repository`, only where the path is free, and reports what it found (RFC 0004,
    /// "Installing the template"). It touches only files and the local git: it opens no database,
    /// so it takes no engine. `update` applies to the guide only, never to GENESIS.
    pub fn genesis_create(
        repository: &Path,
        update: bool,
    ) -> Result<genesis::Report, genesis::GenesisError> {
        genesis::create(repository, update)
    }

    /// Starts a role session for the repository at or above `repository`, in the data directory
    /// from the environment: creates its member as a sub-agent, with its database and key file
    /// under `sessions/<session id>/`, and returns its invitation for pm to add (RFC 0001,
    /// "Starting a role session"). The invitation holds nothing secret.
    pub async fn session_start(repository: &Path) -> Result<Started, Error> {
        Self::session_start_with(repository, Options::from_env()?).await
    }

    /// [`Engine::session_start`], in the data directory `options` names. The device's keys are
    /// not used: a session has keys of its own.
    pub async fn session_start_with(repository: &Path, options: Options) -> Result<Started, Error> {
        Ok(session::start(repository, &options.data).await?)
    }

    /// Starts pm's session for the repository at or above `repository`, in the data directory
    /// from the environment: creates its member as an agent waiting to be paired into the
    /// commissioner's account, with its database and key file under `sessions/<session id>/`,
    /// and returns its pairing request (RFC 0001, "Starting pm"). The request holds nothing
    /// secret.
    pub async fn session_start_pairing(repository: &Path) -> Result<PairingStarted, Error> {
        Self::session_start_pairing_with(repository, Options::from_env()?).await
    }

    /// [`Engine::session_start_pairing`], in the data directory `options` names. The device's
    /// keys are not used: pm has keys of its own.
    pub async fn session_start_pairing_with(
        repository: &Path,
        options: Options,
    ) -> Result<PairingStarted, Error> {
        Ok(session::start_pairing(repository, &options.data).await?)
    }

    /// Completes the pairing of the pm session this engine runs as with the `response`
    /// [`Engine::member_pair`] gave on a device of the account, and returns the session with its
    /// invitation, which now carries the account's certificate, for `nxs member add --role pm`
    /// (RFC 0001, "Starting pm"). pm then holds a certificate, never the account key. A response
    /// that is not this member's changes nothing, and the session still waits to be paired.
    pub async fn session_complete_pairing(&self, response: &str) -> Result<Started, Error> {
        session::complete_pairing(&self.opened, response)
            .await
            .map_err(|e| match e {
                SessionError::Open(e) => Error::Open(e),
                e => Error::Pairing(e),
            })
    }

    /// The invitation of the session this engine runs as, as [`Engine::session_start`] or
    /// [`Engine::session_complete_pairing`] returned it, for a session whose output was lost
    /// (RFC 0001, "Starting pm", "Starting a role session"). It holds nothing secret. pm still
    /// waiting to be paired has no invitation yet, and is refused with [`SessionError::Waiting`];
    /// an engine on the device's member is no session.
    pub async fn session_invitation(&self) -> Result<Started, Error> {
        session::invitation(&self.opened)
            .await
            .map_err(|e| match e {
                SessionError::Open(e) => Error::Open(e),
                e => Error::Pairing(e),
            })
    }

    /// Ends the session this engine runs as, and deletes its database and key file (RFC 0001,
    /// "Ending a session's member"). With a relay setting of its own, its member leaves every
    /// space it holds, and the engine waits on that relay until its writes are confirmed, bounded
    /// by `timeout`; a wait that times out refuses and keeps the database and keys. Without one,
    /// a member that has unconfirmed writes or holds a space is refused, and nothing is deleted.
    /// The last admin of a space it holds leaves nothing and is refused. An engine on the
    /// device's member is no session to end.
    pub async fn session_end(self, timeout: Option<Duration>) -> Result<Ended, Error> {
        Ok(session::end(self.opened, timeout).await?)
    }

    /// [`Engine::session_end`], except that changes the relay refused do not keep the session:
    /// they are dropped with its database and listed in [`Ended::dropped`]. Every other change no
    /// relay confirmed still keeps it (NXS-477).
    pub async fn session_end_dropping_refused(
        self,
        timeout: Option<Duration>,
    ) -> Result<Ended, Error> {
        Ok(session::end_dropping_refused(self.opened, timeout).await?)
    }

    #[cfg(not(target_arch = "wasm32"))]
    /// The data directory the engine's database is in; `None` for an engine in memory.
    pub(crate) fn data(&self) -> Option<&DataDir> {
        self.data.as_ref()
    }

    pub(crate) fn new(opened: Opened, options: Options) -> Self {
        Engine {
            opened,
            data: Some(options.data),
        }
    }
}

/// The options from the environment, and the member `NXS_SESSION` selects. `NXS_SESSION` is read
/// first, so that a bad one fails before anything else.
fn from_env() -> Result<(Options, RunAs), Error> {
    let session = RunAs::session_from_env()?;
    let options = Options::from_env()?;
    let run_as = match session {
        Some(session) => RunAs::Session(session),
        None => RunAs::Device(options.keys.clone()),
    };
    Ok((options, run_as))
}

/// The admission function of a database opened without one: it gives no admission, so the SDK
/// records `admission_failed` on a genesis the relay refused (NXS-607).
pub(crate) async fn no_admission(_identity: String) -> Result<String, RelayError> {
    Err(RelayError::Unavailable)
}

/// Whether a device's own records were written in `opened` (NXS-451, NXS-647): a session writes
/// none, and a failure counts as none, which a later sync tries again.
async fn own_records(opened: &Opened) -> bool {
    opened.session().is_none() && device_join::write_own_records(opened).await.unwrap_or(0) > 0
}

/// The GENESIS step into `opened`, and the repository's origin where none is written yet (RFC
/// 0012, "Who writes it"); whether either wrote. A failure fails no sync.
async fn genesis_and_origin(
    opened: &Opened,
) -> (
    bool,
    Result<genesis_text::Copied, genesis_text::GenesisTextError>,
) {
    let copied = genesis_text::copy(opened).await;
    let recorded = origin::record(opened).await.unwrap_or(false);
    let wrote =
        recorded || matches!(&copied, Ok(c) if c.space == genesis_text::GenesisSpace::Written);
    (wrote, copied)
}

/// What [`housekeeping`] did.
#[cfg(not(target_arch = "wasm32"))]
struct Housekeeping {
    wrote: bool,
    genesis: Option<Result<genesis_text::Copied, genesis_text::GenesisTextError>>,
}

/// The writes a sync makes, all on `opened`, a fresh handle under the write lock (NXS-668).
#[cfg(not(target_arch = "wasm32"))]
async fn housekeeping(opened: &Opened) -> Housekeeping {
    let mut wrote = own_records(opened).await;
    wrote |= factory::space::ensure(opened).await.unwrap_or(0) > 0;
    if opened.checkout().is_none() {
        return Housekeeping {
            wrote,
            genesis: None,
        };
    }
    let (written, copied) = genesis_and_origin(opened).await;
    Housekeeping {
        wrote: wrote || written,
        genesis: Some(copied),
    }
}

/// How long a process that opened for reading waits between two syncs that write on a fresh
/// handle (NXS-668).
#[cfg(not(target_arch = "wasm32"))]
const FRESH_EVERY: Duration = Duration::from_secs(60);

/// Whether this process's next sync writes on a fresh handle: its first, and then once a minute.
#[cfg(not(target_arch = "wasm32"))]
fn fresh_due() -> bool {
    static LAST: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    let mut last = LAST.lock().unwrap_or_else(|e| e.into_inner());
    let now = std::time::Instant::now();
    if last.is_some_and(|at| now.duration_since(at) < FRESH_EVERY) {
        return false;
    }
    *last = Some(now);
    true
}

#[cfg(not(target_arch = "wasm32"))]
/// `report` with the decision files' outcome from `decisions`, each path with whether it was
/// written (or, for a check, would be): a written one is `imported`, one the space holds already
/// `unchanged`; a check counts each and reports one the space does not hold as a difference.
fn with_decisions(
    report: factory::import::Report,
    decisions: &[(String, bool)],
) -> factory::import::Report {
    use factory::import::{Report, State};
    match report {
        Report::Imported { commit, mut files } => {
            for file in &mut files {
                let path = format!("factory/{}", file.path);
                if let Some((_, written)) = decisions.iter().find(|(p, _)| *p == path) {
                    file.state = match written {
                        true => State::Imported,
                        false => State::Unchanged,
                    };
                } else if file.path.starts_with("decisions/") && file.path.ends_with(".md") {
                    file.state = State::Skipped;
                }
            }
            Report::Imported { commit, files }
        }
        Report::Checked {
            commit,
            checked,
            mut differences,
            space_only,
        } => {
            differences.extend(
                decisions
                    .iter()
                    .filter(|(_, missing)| *missing)
                    .map(|(path, _)| path.clone()),
            );
            differences.sort();
            Report::Checked {
                commit,
                checked: checked + decisions.len(),
                differences,
                space_only,
            }
        }
    }
}

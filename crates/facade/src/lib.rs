//! v2's library seam (RFC 0001, "The library seam"), built as `crates/facade` until the cut-over (NEX-194) names it `nexus-flow-facade`.

mod board;
mod device;
mod engine;
mod factory_text;
pub mod genesis;
mod genesis_text;
mod goals;
mod init;
pub mod install;
pub mod merge_gate;
#[cfg(not(target_arch = "wasm32"))]
mod migrate;
#[cfg(not(target_arch = "wasm32"))]
mod migrate_linear;
mod pairing_requests;
mod recovery_code;
mod relay_pairing;
pub mod release_notes;
mod repository_spaces;
#[cfg(not(target_arch = "wasm32"))]
mod request_pairing;
mod requests;
mod session_space;
mod status;
mod tickets;
mod usage;
mod wrong_space;

pub use engine::{
    checkout_origin, clear_manufaktio, clear_session_manufaktio, record_admission,
    record_session_admission, record_session_sign_in, record_sign_in, repository_account,
    repository_space, repository_stage, set_manufaktio, set_relay, set_relay_from_env,
    set_session_manufaktio, set_session_relay, write_repository_account, write_repository_stage,
    Engine, Error, Options, RepositoryAccount,
};
pub use init::{init, init_with, Init};
#[cfg(not(target_arch = "wasm32"))]
pub use migrate::MigrateOptions;
#[cfg(not(target_arch = "wasm32"))]
pub use migrate_linear::LinearImportOptions;
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_migrate::command::CommandError as MigrateError;
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_migrate::linear::command::LinearCommandError as LinearImportError;
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_migrate::linear::report::{
    ImportCounts as LinearImportCounts, ImportEntry as LinearImportEntry,
    ImportReport as LinearImportReport, ImportState as LinearImportState,
    NotCarried as LinearNotCarried, PlannedTicket as LinearPlannedTicket,
    SnapshotInfo as LinearSnapshotInfo,
};
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_migrate::report::{
    Counts as MigrationCounts, MigrationReport, Report as MigrationReportEntry,
    ReportState as MigrationReportState, WorkspaceInfo as MigrationWorkspace,
};
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_migrate::verify::Mismatch as MigrationMismatch;
pub use nexus_flow_store::board::{
    entry_link, is_ticket_link, BoardAction, BoardChange, BoardDetail, BoardEntry, BoardError,
    BoardEvent, BoardFilter, BoardPost, BoardReply, BoardWatch, EntryChange, EntryGoal, EntryKind,
    EntryState, GoalChoice, GoalSource, GoalSpace, Held, HeldReason, Person, ReplyKind, Side, Turn,
};
pub use nexus_flow_store::challenge::Challenge as PairingChallenge;
pub use nexus_flow_store::challenge::Closed as PairingClosed;
pub use nexus_flow_store::challenge::MemberRole as PairingSpaceRole;
pub use nexus_flow_store::config::{ConfigError, Problem};
pub use nexus_flow_store::coordination::JoinError;
pub use nexus_flow_store::data_dir::{DataDir, DataDirError, Platform};
/// The write lock of a database (NXS-668): commands that write the same database at the same time
/// wait for each other. It is off unless a process turns it on, as the `nxs` binary does; an
/// embedder that writes a database beside `nxs` turns it on once at start, before its first open,
/// with `write_lock::enable(wait, waiting)`, where `wait` is how long an open waits for another
/// process and `waiting` is called once when it starts to wait. A process that only reads says so
/// with `write_lock::reading()`, and a handle that stays open lets go with
/// `Engine::stop_writing`.
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_store::database_lock as write_lock;
pub use nexus_flow_store::decisions::{
    Decision, DecisionError, DecisionFilter, DecisionIndexLine, DecisionKey, Linked, NewDecision,
    Subject, SubjectKind,
};
pub use nexus_flow_store::device::{
    Admission, AdmissionOutcome, DeviceSettings, Manufaktio, NotARelayUrl, RelayUrl, SettingsError,
    SignIn,
};
pub use nexus_flow_store::device_join::{
    DeviceJoinError, DevicePaired, JoinState, Joining as DeviceJoining,
};
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_store::device_join::{RelayRequest, RelayWait};
pub use nexus_flow_store::factory::change::{Changed as FactoryChanged, Edit as FactoryEdit};
pub use nexus_flow_store::factory::compare::{same_rendered, unpadded};
pub use nexus_flow_store::factory::copies::{
    Copied as FactoryCopy, Difference as FactoryCopyDifference, Mode as FactoryCopiesMode,
    Report as FactoryCopies,
};
pub use nexus_flow_store::factory::export::Exported as FactoryExported;
pub use nexus_flow_store::factory::import::{
    Imported as FactoryImported, Report as FactoryImport, State as FactoryImportState,
};
pub use nexus_flow_store::factory::outline::{
    outline, render as render_outline, Entry as OutlineEntry,
};
pub use nexus_flow_store::factory::prime::{Rule, Rules, Source as RuleSource};
pub use nexus_flow_store::factory::proposal::{
    NewProposal as NewFactoryProposal, Proposal as FactoryProposal,
    ProposalDetail as FactoryProposalDetail, ProposalError as FactoryProposalError,
    ProposalStatus as FactoryProposalStatus,
};
pub use nexus_flow_store::factory::read::{
    Change as FactoryChange, History as FactoryHistory, Part as FactoryPart,
    ReadError as FactoryReadError, Shown as FactoryText,
};
pub use nexus_flow_store::genesis_text::{
    Copied as GenesisCopied, Genesis, GenesisFile, GenesisSpace, GenesisTextError,
};
pub use nexus_flow_store::goals::{
    FoundGoal, Goal, GoalDetail, GoalEdit, GoalError, GoalFilter, GoalPlace, GoalScope, GoalStatus,
    GoalTicket, MovedFrom as GoalMovedFrom, MovedTo as GoalMovedTo, NewGoal, NotAGoalStatus,
    StatusChange,
};
pub use nexus_flow_store::id::{NotASessionId, NotASpaceId, SessionId, SpaceId};
pub use nexus_flow_store::member_select::{SessionFiles, SessionVarError};
pub use nexus_flow_store::members::prime_block::{
    PrimeBlock, PrimeMode, PrimeTickets, RoleError, RoleErrorCode, DEFAULT_BUDGET,
};
pub use nexus_flow_store::members::{
    Member, MemberError, MemberKind, SessionRecord, SessionRole, TicketRef,
};
pub use nexus_flow_store::memory::{CaughtUpError, Invited, SyncState};
pub use nexus_flow_store::memory_exists::DatabaseKind;
pub use nexus_flow_store::memory_pairing::{
    invitation_fingerprint, Following as AccountRequestsFollowing, Incoming as AccountRequest,
    InvitationFingerprint, PairingError, Requested as AccountPairingRequest, SessionAdded,
    Waiting as AccountPairingWait,
};
pub use nexus_flow_store::memory_recovery::{RecoveryCode, RecoveryError};
pub use nexus_flow_store::memory_repository::{
    Activity as RepositorySpaceActivity, CreateError as RepositorySpaceError,
    Found as FoundRepositorySpaces,
};
pub use nexus_flow_store::memory_spaces::Listed as ListedSpace;
pub use nexus_flow_store::origin::Origin as RepositoryOrigin;
pub use nexus_flow_store::pairing_confirmed::Confirmation as PairingConfirmation;
pub use nexus_flow_store::pairing_requests::{
    AnswerState, Answered as PairingAnswered, PairingKind, PairingRequest, PairingRequests,
    PairingRequestsError,
};
pub use nexus_flow_store::repo_root::RootError;
pub use nexus_flow_store::requests::{
    Coordination, CoordinationError, Direction, NewRequest, NotARequestStatus, Repository, Request,
    RequestChange, RequestDetail, RequestError, RequestEvent, RequestFilter, RequestGoal,
    RequestStatus, RequestTicket, RequestTransition, RequestWatch, ThreadEntry,
};
pub use nexus_flow_store::session::{
    Ended as SessionEnded, PairingStarted as SessionPairingStarted, RefusedChange, SessionError,
    Started as SessionStarted,
};
#[cfg(not(target_arch = "wasm32"))]
pub use nexus_flow_store::session::{PairingEvent, PairingRequested, PairingWaiting};
pub use nexus_flow_store::session_space::Found as SessionSpace;
pub use nexus_flow_store::space::{
    DeviceKeys, InitError, InitReport, StorageReason, SyncMode, KEYCHAIN_ADVICE,
};
pub use nexus_flow_store::space_find::Found as FoundSpace;
pub use nexus_flow_store::space_kind::{SpaceKind, WrongSpace};
pub use nexus_flow_store::space_merge::{
    Candidate as MergeCandidate, MergeError, Merged, Plan as MergePlan,
};
pub use nexus_flow_store::space_move::{Moved as MovedSpace, Own};
pub use nexus_flow_store::status::draft::{DraftGoal, DraftOptions, StatusDraft, Template};
pub use nexus_flow_store::status::health::{Counts, Health, HealthBasis, Verdict};
pub use nexus_flow_store::status::lines::{
    DecisionTarget, ItemKind, ItemTarget, StatusItem, TicketTarget,
};
pub use nexus_flow_store::status::note::{
    Elsewhere, ElsewhereKind, MissingKind, NewItem, NewStatusNote, NewTarget, NoteItem, NoteRef,
    NoteTarget, StatusNote, TargetState, WrittenNote,
};
pub use nexus_flow_store::status::read::{
    NoteKey, StatusFilter, WaitingItem, WaitingNote, DEFAULT_LIMIT,
};
pub use nexus_flow_store::status::secrets::{SecretInNote, SecretPattern};
pub use nexus_flow_store::status::StatusError;
pub use nexus_flow_store::subscribe::{Change, Origin, Subscription};
pub use nexus_flow_store::sync::{
    Behind, SpaceBehind, SpaceNotAdded, SpaceRefused, SyncError, SyncStatus,
};
pub use nexus_flow_store::tickets::keys::{Key as TicketKey, KeyError};
pub use nexus_flow_store::tickets::{
    ArchiveReason, BatchResult, Derived, Edge, Focus, FocusGoal, GoalReference, History, Holder,
    NewNote, NewReference, NewTicket, NewWork, NextPage, Note, Reference, RootOutcome, Ticket,
    TicketClose, TicketError, TicketQuery, TicketRequest, TicketUpdate, V1Change, V1Value,
    WorkLink,
};
pub use nexus_flow_store::token_relay::RelayError;
pub use usage::ModuleUsage;
pub use wrong_space::coordination_wrong_space;

/// The store's test helpers, for the tests of the crates above the seam: invitations of members
/// nexus-flow cannot start yet.
#[cfg(feature = "test-support")]
pub use nexus_flow_store::testing;

/// The migrate crate's test helpers and the surroundings `nxs migrate` looks at, for the tests of
/// the crates above the seam.
#[cfg(feature = "test-support")]
pub mod migrate_testing {
    pub use crate::migrate::testing::set_surroundings;
    pub use nexus_flow_migrate::report::probes::Surroundings;
    pub use nexus_flow_migrate::testing::{failed_verification, late_redaction, log, v1_workspace};
}

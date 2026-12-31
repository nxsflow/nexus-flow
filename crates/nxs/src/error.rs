//! Errors as v1 prints them (RFC 0001, "Reading and writing"; RFC 0002, "JSON"): the error object
//! `{"error":{"kind":"<code>","msg":"<message>"}}` on stdout with exit code 1, where `kind` is a
//! stable code an agent matches on and `msg` is for a person. With `--md`, `error: <msg>` goes to
//! stderr instead, as v1's human output does; in the pretty format, three lines go to stderr:
//! what failed, what to do, and the code (NXS-330). The codes are v1's, `no_key_store` (NEX-224),
//! `key_store_access_denied` for a macOS keychain that refuses this build the device's keys
//! (NXS-525), `timeout` (NEX-102) and
//! `refused` (NXS-228); the member commands use v1's `forbidden` and `not_found` (NEX-99), and
//! `no_free_tag` from RFC 0002 (NEX-108), and `nxs ticket close` RFC 0002's `close_needs_work` and
//! `close_needs_replacement` (NEX-113); a retired v1 entry point is `retired_entry_point`
//! (RFC 0008, NEX-191); `nxs decision add` refuses with
//! `validation`, or `not_found` for a decision to supersede that the local copy does not hold.
//! The coordination commands refuse a second coordination space and a repository name another
//! repository holds with `conflict`, and a name two records hold with RFC 0009's
//! `repository_name_ambiguous`. `nxs goal add`, `status` and `edit` refuse with RFC 0005's
//! `no_coordination_space`, `goal_not_found` and `goal_change_needs_a_person`, and
//! `nxs ticket ref --serves` the first two and `goal_already_served`. The `nxs request` commands
//! refuse a role session with `forbidden`, a request to a repository that left with `conflict`,
//! a request the local copy does not hold with `not_found`, and a move `nxs`'s rule does not allow
//! with RFC 0009's `request_transition_not_allowed`. `nxs device join`
//! refuses a device that belongs to an account with `conflict`, and `nxs device pair` a pairing
//! this member may not make with `forbidden`. A write into the wrong kind of space prints the
//! store's code for the kind the write needs, `not_a_ticket_space`, `not_a_repository_space` or
//! `not_a_coordination_space`, or `space_kind_unknown` for a space whose kind the store cannot
//! read (decided by the owner, NXS-225); a refusal without a code is `validation`.

use nexus_flow_facade::merge_gate::GitError;
use nexus_flow_facade::{
    BoardError, CaughtUpError, ConfigError, CoordinationError, DataDirError, DecisionError,
    DeviceJoinError, Error, FactoryProposalError, FactoryReadError, GenesisTextError, GoalError,
    InitError, JoinError, KeyError, MemberError, MergeError, MigrateError, PairingError,
    PairingRequestsError, Problem, RecoveryError, RequestError, RootError, SessionError,
    StatusError, SyncError, TicketError, WrongSpace,
};

use crate::manufaktio::KeyStoreError;
use crate::output::Format;
use crate::Outcome;

/// The stable codes of the error object.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// No `nexus-flow.toml` from the folder upward: run `nxs init`.
    NoWorkspace,
    /// A setting, a file or an argument is not one `nxs` accepts.
    Validation,
    /// What would be written is already there, and `nxs` does not overwrite it.
    Conflict,
    /// Reading or writing the disk or the database failed.
    Io,
    /// The machine has no key store, where `nxs` keeps the device's keys (NEX-224).
    NoKeyStore,
    /// The macOS keychain holds the device's keys but refuses them to this build of `nxs`: allow
    /// it in Keychain Access, or run a signed release (NXS-525).
    KeyStoreAccessDenied,
    /// `nxs sync --timeout` passed while something was still behind or unconfirmed (NEX-102).
    Timeout,
    /// Another nxs command that writes the same database held its lock for the whole wait
    /// (NXS-668).
    DatabaseBusy,
    /// The relay refused changes of a space, such as a relay that does not allow the space's
    /// creator, so they stay on this device (NXS-228).
    Refused,
    /// The device must sign in to manufakt.io again before its relay takes its changes: run
    /// `nxs sign-in` (RFC 0001, "When the sign-in lapses"; NXS-403).
    SignInRequired,
    /// The person cancelled a session's sign-in on the broker's page (RFC 0011).
    SignInDenied,
    /// A session's device code ended, or none waits: run `nxs sign-in --device` again (RFC 0011).
    SignInExpired,
    /// pm's grant holds the 20 session grants it may: a role session's sign-in past the broker's
    /// cap (RFC 0011, "Role sessions sign in on pm's grant"; NXS-463).
    TooManySessions,
    /// The person declined pm's pairing request on a device of the account (RFC 0011).
    PairingDeclined,
    /// The pairing request is no longer open: it lapsed, was withdrawn, or another device
    /// answered it (RFC 0001, "Pairing through the relay"; RFC 0011).
    PairingExpired,
    /// The account this machine paired into is not confirmed: the person answered no or stopped
    /// the prompt, so the machine left it (NXS-540).
    AccountNotConfirmed,
    /// Accepting or declining a pairing request needs a person at a terminal (RFC 0011, "The
    /// person accepts").
    TerminalRequired,
    /// This member may not do it, such as a member that is not an admin adding or removing one.
    Forbidden,
    /// What the command names does not exist, such as a member that is not one.
    NotFound,
    /// Every one of the 936 ticket tags is held, so `nxs member add` has none to give (RFC 0002).
    NoFreeTag,
    /// `nxs` was started as `nxf`, `nxm` or `nxc`, which v2 retires (RFC 0008, NEX-191).
    RetiredEntryPoint,
    /// More than one repository record holds the name (RFC 0009).
    RepositoryNameAmbiguous,
    /// No ticket of the space holds the key or object id (RFC 0002).
    KeyNotFound,
    /// More than one ticket holds the key; the message lists each (RFC 0002).
    AmbiguousKey,
    /// Two or more notes of the day no note corrects; the message lists their ids and headlines
    /// (RFC 0007, "Reading notes").
    AmbiguousNote,
    /// The space holds no tickets, such as a coordination space (RFC 0002).
    NotATicketSpace,
    /// The write needs a repository space, and the space is of another kind (RFC 0007; decided
    /// by the owner, NXS-225).
    NotARepositorySpace,
    /// The write needs a coordination space, and the space is of another kind (decided by the
    /// owner, NXS-225).
    NotACoordinationSpace,
    /// The store cannot read the kind of the space written into, so it takes no write (decided
    /// by the owner, NXS-225).
    SpaceKindUnknown,
    /// The member holds a freed tag and its copy has not synced yet: run `nxs sync` (RFC 0002,
    /// NEX-247).
    NotSynced,
    /// The writing member's record has no tag: run `nxs member retag` (RFC 0002, NEX-247).
    NoTag,
    /// A ticket closed as done has no work link (RFC 0002).
    CloseNeedsWork,
    /// `nexus-flow.toml` names no coordination space, where goals live (RFC 0005).
    NoCoordinationSpace,
    /// No goal of the coordination space has the key or object id (RFC 0005).
    GoalNotFound,
    /// The ticket already serves the goal (RFC 0005).
    GoalAlreadyServed,
    /// Only a person sets a goal's status other than proposed or moves it; this member is an
    /// agent (RFC 0005).
    GoalChangeNeedsAPerson,
    /// A goal moves from a repository to the coordination only, never back (RFC 0013).
    GoalMoveIsOneWay,
    /// A ticket closed as replaced names no ticket that carries the work on (RFC 0002).
    CloseNeedsReplacement,
    /// `nxs`'s rule has no row for the request's status and the transition, or the row is the
    /// other side's; the message names both (RFC 0009).
    RequestTransitionNotAllowed,
    /// `nxs self-update` refused a release it could not trust: no public key in the binary, a
    /// digest or signature that does not match, or a download from another origin (v1's code).
    Verification,
    /// A text of a status note holds a secret by a known pattern; the message names the field
    /// and the pattern, never the match (RFC 0007).
    SecretInNote,
    /// Only a member with the role `pm`, `owner` or `developer` writes a status note (RFC 0007,
    /// NEX-68).
    StatusWriterNotAllowed,
    /// A note's health differs from the computed one, and no `health_why` says why (RFC 0007).
    HealthOverrideNeedsReason,
    /// A refusal of `nxs migrate` with the code RFC 0008 gives it, such as `no_space`,
    /// `not_admin` or `nothing_to_migrate`.
    Migration(&'static str),
    /// A goal's target date is not a calendar day `YYYY-MM-DD` (RFC 0014).
    TargetDateInvalid,
    /// A refusal of a board command with the code RFC 0014 gives it: `board_change_needs_a_person`,
    /// `board_not_your_entry`, `board_read_only`, `goal_required` or `ticket_link_invalid`.
    Board(&'static str),
    /// `nxs`'s rule has no row for the change from the entry's state, which the error object
    /// carries as `state` (RFC 0014).
    BoardTransitionNotAllowed(&'static str),
    /// The write needs a factory space, and the space is of another kind (RFC 0013).
    NotAFactorySpace,
    /// A read of the factory refused with the store's code, such as `factory_space_missing`,
    /// `factory_space_not_held` or `factory_part_missing` (RFC 0013).
    Factory(&'static str),
}

impl Kind {
    pub fn as_str(self) -> &'static str {
        match self {
            Kind::NoWorkspace => "no_workspace",
            Kind::Validation => "validation",
            Kind::Conflict => "conflict",
            Kind::Io => "io",
            Kind::NoKeyStore => "no_key_store",
            Kind::KeyStoreAccessDenied => "key_store_access_denied",
            Kind::Timeout => "timeout",
            Kind::DatabaseBusy => "database_busy",
            Kind::Refused => "refused",
            Kind::SignInRequired => "sign_in_required",
            Kind::SignInDenied => "sign_in_denied",
            Kind::SignInExpired => "sign_in_expired",
            Kind::TooManySessions => "too_many_sessions",
            Kind::PairingDeclined => "pairing_declined",
            Kind::PairingExpired => "pairing_expired",
            Kind::AccountNotConfirmed => "account_not_confirmed",
            Kind::TerminalRequired => "terminal_required",
            Kind::Forbidden => "forbidden",
            Kind::NotFound => "not_found",
            Kind::NoFreeTag => "no_free_tag",
            Kind::RetiredEntryPoint => "retired_entry_point",
            Kind::RepositoryNameAmbiguous => "repository_name_ambiguous",
            Kind::KeyNotFound => "key_not_found",
            Kind::AmbiguousKey => "ambiguous_key",
            Kind::AmbiguousNote => "ambiguous_note",
            Kind::NotATicketSpace => "not_a_ticket_space",
            Kind::NotARepositorySpace => "not_a_repository_space",
            Kind::NotACoordinationSpace => "not_a_coordination_space",
            Kind::SpaceKindUnknown => "space_kind_unknown",
            Kind::NotSynced => "not_synced",
            Kind::NoTag => "no_tag",
            Kind::CloseNeedsWork => "close_needs_work",
            Kind::NoCoordinationSpace => "no_coordination_space",
            Kind::GoalNotFound => "goal_not_found",
            Kind::GoalAlreadyServed => "goal_already_served",
            Kind::GoalChangeNeedsAPerson => "goal_change_needs_a_person",
            Kind::GoalMoveIsOneWay => "goal_move_is_one_way",
            Kind::CloseNeedsReplacement => "close_needs_replacement",
            Kind::RequestTransitionNotAllowed => "request_transition_not_allowed",
            Kind::Verification => "verification",
            Kind::SecretInNote => "secret_in_note",
            Kind::StatusWriterNotAllowed => "status_writer_not_allowed",
            Kind::HealthOverrideNeedsReason => "health_override_needs_reason",
            Kind::Migration(code) | Kind::Board(code) | Kind::Factory(code) => code,
            Kind::TargetDateInvalid => "target_date_invalid",
            Kind::BoardTransitionNotAllowed(_) => "board_transition_not_allowed",
            Kind::NotAFactorySpace => "not_a_factory_space",
        }
    }
}

/// An error `nxs` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CliError {
    pub kind: Kind,
    pub msg: String,
}

impl CliError {
    /// A command line clap could not parse: its first line, without clap's `error: `.
    pub fn usage(e: &clap::Error) -> Self {
        let text = e.render().to_string();
        let line = text.lines().next().unwrap_or_default();
        CliError {
            kind: Kind::Validation,
            msg: line.strip_prefix("error: ").unwrap_or(line).to_owned(),
        }
    }

    /// What the process prints for this error in `format`, and its exit code. Run as pm's
    /// session before it is paired, an error that finds no space to read says to request the
    /// pairing first ([`crate::unpaired`]).
    pub fn outcome(&self, format: Format) -> Outcome {
        let advised = crate::unpaired::advised(&self.kind, &self.msg);
        let msg = advised.as_deref().unwrap_or(&self.msg);
        match format {
            Format::Json => {
                let mut object = serde_json::json!({
                    "error": { "kind": self.kind.as_str(), "msg": msg }
                });
                if let Kind::BoardTransitionNotAllowed(state) = self.kind {
                    object["error"]["state"] = serde_json::Value::from(state);
                }
                Outcome {
                    stdout: format!("{object}\n").into_bytes(),
                    stderr: Vec::new(),
                    code: 1,
                }
            }
            Format::Md => Outcome {
                stdout: Vec::new(),
                stderr: format!("error: {msg}\n").into_bytes(),
                code: 1,
            },
            Format::Pretty(style) => Outcome {
                stdout: Vec::new(),
                stderr: style.error(self.kind.as_str(), msg).into_bytes(),
                code: 1,
            },
        }
    }
}

/// A key store that refuses the sign-in's refresh token to this build is
/// `key_store_access_denied`; one that cannot be reached is `no_key_store` (NXS-576).
impl From<KeyStoreError> for CliError {
    fn from(e: KeyStoreError) -> Self {
        let kind = match e {
            KeyStoreError::Unreachable(_) => Kind::NoKeyStore,
            KeyStoreError::Refused { .. } => Kind::KeyStoreAccessDenied,
        };
        CliError {
            kind,
            msg: e.to_string(),
        }
    }
}

impl From<DataDirError> for CliError {
    fn from(e: DataDirError) -> Self {
        CliError {
            kind: Kind::Validation,
            msg: e.to_string(),
        }
    }
}

impl From<PairingRequestsError> for CliError {
    fn from(e: PairingRequestsError) -> Self {
        CliError {
            kind: pairing_requests_kind(&e),
            msg: e.to_string(),
        }
    }
}

impl From<Error> for CliError {
    fn from(e: Error) -> Self {
        let msg = e.to_string();
        let kind = match &e {
            Error::DataDir(_) | Error::Session(_) => Kind::Validation,
            Error::Open(open) => open_kind(open),
            Error::Sync(sync) => sync_kind(sync),
            Error::CaughtUp(caught_up) => caught_up_kind(caught_up),
            Error::Root(root) => root_kind(root),
            Error::Install(_) => Kind::Io,
            Error::Genesis(genesis) => crate::cmd::genesis::genesis_kind(genesis),
            Error::Member(member) => member_kind(member),
            Error::Decision(decision) => decision_kind(decision),
            Error::Coordination(coordination) => coordination_kind(coordination),
            Error::Git(GitError::NotACommit { .. }) => Kind::Validation,
            Error::Git(GitError::Failed { .. }) => Kind::Io,
            Error::Ticket(ticket) => ticket_kind(ticket),
            Error::Goal(goal) => goal_kind(goal),
            Error::Request(request) => request_kind(request),
            Error::Board(board) => board_kind(board),
            Error::Status(status) => status_kind(status),
            Error::GenesisText(genesis) => genesis_text_kind(genesis),
            Error::Factory(factory) => factory_kind(factory),
            Error::FactoryProposal(proposal) => factory_proposal_kind(proposal),
            Error::MergeGateInput(_) => Kind::Validation,
            Error::SessionEnd(session) | Error::Pairing(session) => session_kind(session),
            Error::DeviceJoin(join) => device_join_kind(join),
            Error::Merge(merge) => merge_kind(merge),
            Error::PairingRequests(requests) => pairing_requests_kind(requests),
            Error::RelayPairing(pairing) => relay_pairing_kind(pairing),
            Error::Recovery(RecoveryError::WrongWord { .. }) => Kind::Validation,
            Error::Recovery(RecoveryError::Database { .. }) => Kind::Io,
            Error::Migrate(migrate) => migrate_kind(migrate),
        };
        CliError { kind, msg }
    }
}

/// A refusal of `nxs migrate` prints RFC 0008's code; one whose code the owner has not decided
/// yet is `validation`, and a database that could not be opened, read or written what it is
/// elsewhere.
fn migrate_kind(e: &MigrateError) -> Kind {
    if let Some(code) = e.code() {
        return Kind::Migration(code);
    }
    match e {
        MigrateError::Open(open) => open_kind(open),
        MigrateError::Replay(_) | MigrateError::Decision(_) => Kind::Io,
        _ => Kind::Validation,
    }
}

/// A draft's options or a note's fields that break a rule are `validation`, as a ticket's are;
/// the refusals RFC 0007 names are their own kinds, a write into a coordination space is
/// `not_a_repository_space`, a `corrects` or a key that names no note is `not_found`, a day of
/// two uncorrected notes `ambiguous_note`, and a read that
/// failed is what the module it read gives.
fn status_kind(e: &StatusError) -> Kind {
    match e {
        StatusError::NotATime { .. }
        | StatusError::NotADate { .. }
        | StatusError::UnknownTimeZone { .. }
        | StatusError::SinceNotBeforeUntil { .. }
        | StatusError::Empty { .. }
        | StatusError::NotOneLine { .. }
        | StatusError::TooLong { .. }
        | StatusError::UnknownKind { .. }
        | StatusError::UnknownTarget { .. }
        | StatusError::NotAnHttpsUrl { .. }
        | StatusError::CorrectsOtherDate { .. } => Kind::Validation,
        StatusError::SecretInNote(_) => Kind::SecretInNote,
        StatusError::WriterNotAllowed { .. } => Kind::StatusWriterNotAllowed,
        StatusError::OverrideNeedsReason { .. } => Kind::HealthOverrideNeedsReason,
        StatusError::UnknownNote { .. }
        | StatusError::KeyNotFound { .. }
        | StatusError::NoNote { .. } => Kind::NotFound,
        StatusError::AmbiguousNote { .. } => Kind::AmbiguousNote,
        StatusError::AmbiguousKey { .. } => Kind::AmbiguousKey,
        StatusError::WrongSpace(e) => wrong_space_kind(e),
        StatusError::Write(_) => Kind::Io,
        StatusError::Ticket(ticket) => ticket_kind(ticket),
        StatusError::Decision(decision) => decision_kind(decision),
        StatusError::Goal(goal) => goal_kind(goal),
        StatusError::Database { .. } => Kind::Io,
    }
}

/// GENESIS in the space (RFC 0004): a step without a checkout is `no_workspace`, a file that is
/// not text `validation`, a space the device does not hold yet `not_synced`, a write into a space
/// of another kind its wrong-space code, and git or the database failing `io`.
fn genesis_text_kind(e: &GenesisTextError) -> Kind {
    match e {
        GenesisTextError::NoCheckout => Kind::NoWorkspace,
        GenesisTextError::NotUtf8 { .. } => Kind::Validation,
        GenesisTextError::NotHeld { .. } => Kind::NotSynced,
        GenesisTextError::WrongSpace(e) => wrong_space_kind(e),
        GenesisTextError::Git | GenesisTextError::Database { .. } => Kind::Io,
    }
}

/// A read of the factory (RFC 0013): the database failing is `io`, every other refusal its own
/// code.
fn factory_kind(e: &FactoryReadError) -> Kind {
    match e {
        FactoryReadError::Database { .. } => Kind::Io,
        e => Kind::Factory(e.code()),
    }
}

/// A proposal of a change to a rule (RFC 0013): the database failing is `io`; a ticket that
/// cannot be resolved or a key that cannot be minted the kind a ticket's would be; a write into
/// the wrong kind of space its wrong-space code; every other refusal its own code.
fn factory_proposal_kind(e: &FactoryProposalError) -> Kind {
    match e {
        FactoryProposalError::Read(read) => factory_kind(read),
        FactoryProposalError::Key(key) => key_kind(key),
        FactoryProposalError::WrongSpace(e) => wrong_space_kind(e),
        FactoryProposalError::Validation { .. } => Kind::Validation,
        FactoryProposalError::Database { .. } => Kind::Io,
        // The proposal and a change since it was written both change a block: the rule's state
        // refuses it, as a stale write is refused.
        FactoryProposalError::Conflict { .. } => Kind::Conflict,
        e => Kind::Factory(e.code()),
    }
}

fn session_kind(e: &SessionError) -> Kind {
    match e {
        SessionError::Open(open) => open_kind(open),
        SessionError::NotASession => Kind::Validation,
        // The session's database holds what would be lost with it: refused, as an overwrite is.
        SessionError::Unconfirmed { .. } => Kind::Conflict,
        // The relay did not confirm the session's writes in time, so the database is kept: the
        // same refusal once the wait timed out (decision 2026-11-29-NEX-100, NXS-310).
        SessionError::NotConfirmed { .. } => Kind::Conflict,
        // The relay refused the session's writes, which stay in its database: as a refused sync.
        SessionError::Refused { .. } => Kind::Refused,
        // NoCentralDB refused the delete: the database holds what would be lost, as above.
        SessionError::NotDeleted { .. } => Kind::Conflict,
        // The last admin of a space may not leave it: the space's state refuses it.
        SessionError::LastAdmin { .. } => Kind::Conflict,
        // A role session, or a pm paired already: the session's state refuses it.
        SessionError::NotWaiting { .. } => Kind::Conflict,
        // pm still waits to be paired: the session's state refuses it, as the reverse does.
        SessionError::Waiting { .. } => Kind::Conflict,
        SessionError::Pairing { .. } => Kind::Validation,
        // RFC 0011, "Joining the person's account without a scan": its table of errors.
        SessionError::RoleSession { .. } => Kind::Validation,
        SessionError::NoMailbox => Kind::NotFound,
        SessionError::MailboxDoesNotHold { .. } => Kind::Forbidden,
        SessionError::NotAllowed { .. } => Kind::Conflict,
        SessionError::Declined => Kind::PairingDeclined,
        SessionError::Expired { .. } => Kind::PairingExpired,
    }
}

/// A device that belongs to an account already is `conflict`, as a pm paired already is: its
/// state refuses it. A pairing this member may not make is `forbidden`, as for the member
/// commands (NEX-99).
/// A catch-up that did not end: `timeout` when it ran out of time, `refused` when the relay
/// refused the member or a space.
fn caught_up_kind(e: &CaughtUpError) -> Kind {
    match e {
        CaughtUpError::TimedOut(_) => Kind::Timeout,
        CaughtUpError::Open(open) => open_kind(open),
        CaughtUpError::Removed { .. }
        | CaughtUpError::Relay { .. }
        | CaughtUpError::NotAdmitted { .. } => Kind::Refused,
    }
}

/// The account's pairing requests (RFC 0001, "Pairing through the relay"): a database that may
/// follow no mailbox is `conflict`, a wrong word `validation`, a request that lapsed, was
/// withdrawn, was answered by another device or waits no more for this device `pairing_expired`,
/// one declined after the third wrong pair of words `pairing_declined`, and a device that did not
/// catch up on the account's spaces before it accepted a device as its catch-up says (NXS-630).
fn pairing_requests_kind(e: &PairingRequestsError) -> Kind {
    match e {
        PairingRequestsError::NotAllowed { .. } => Kind::Conflict,
        PairingRequestsError::WrongWord { .. } => Kind::Validation,
        PairingRequestsError::Lapsed
        | PairingRequestsError::Withdrawn
        | PairingRequestsError::Answered
        | PairingRequestsError::NotWaiting { .. } => Kind::PairingExpired,
        PairingRequestsError::Declined => Kind::PairingDeclined,
        PairingRequestsError::Sync(SyncError::TimedOut(_)) => Kind::Timeout,
        PairingRequestsError::Sync(SyncError::NoRelay) => Kind::Conflict,
        PairingRequestsError::Sync(SyncError::Refused(_)) => Kind::Refused,
        PairingRequestsError::Sync(SyncError::SignInRequired { .. }) => Kind::SignInRequired,
        PairingRequestsError::Sync(SyncError::KeyStore { .. }) => Kind::NoKeyStore,
        PairingRequestsError::Sync(SyncError::KeyStoreAccessDenied { .. }) => {
            Kind::KeyStoreAccessDenied
        }
        PairingRequestsError::Sync(SyncError::Open(open)) => open_kind(open),
        PairingRequestsError::NotCaughtUp(caught_up) => caught_up_kind(caught_up),
        PairingRequestsError::Database { .. } => Kind::Io,
    }
}

fn relay_pairing_kind(e: &PairingError) -> Kind {
    match e {
        PairingError::NotAllowed { .. } => Kind::Conflict,
        PairingError::Expired { .. }
        | PairingError::Lapsed
        | PairingError::Withdrawn
        | PairingError::Answered
        | PairingError::NotWaiting { .. } => Kind::PairingExpired,
        PairingError::Declined => Kind::PairingDeclined,
        PairingError::NoMailbox | PairingError::Certificate { .. } => Kind::Forbidden,
        PairingError::Invalid { .. } | PairingError::WrongWord { .. } => Kind::Validation,
        PairingError::NotCaughtUp(caught_up) => caught_up_kind(caught_up),
        PairingError::NotACoordination { .. } => Kind::NotACoordinationSpace,
        PairingError::Database { .. } => Kind::Io,
    }
}

fn sync_kind(e: &SyncError) -> Kind {
    match e {
        SyncError::TimedOut(_) => Kind::Timeout,
        SyncError::NoRelay => Kind::Validation,
        SyncError::Refused(_) => Kind::Refused,
        SyncError::SignInRequired { .. } => Kind::SignInRequired,
        SyncError::KeyStore { .. } => Kind::NoKeyStore,
        SyncError::KeyStoreAccessDenied { .. } => Kind::KeyStoreAccessDenied,
        SyncError::Open(open) => open_kind(open),
    }
}

/// A merge that cannot run, or a space that is not one to merge into, is a `conflict`, as the
/// setup's other stops before a move are (RFC 0012, "When a second copy of the project merges").
fn merge_kind(e: &MergeError) -> Kind {
    match e {
        MergeError::Init(open) => open_kind(open),
        MergeError::Database(_) | MergeError::Write(_) => Kind::Io,
        MergeError::NotMergeable(_) | MergeError::Stopped => Kind::Conflict,
        MergeError::Sync(sync) => sync_kind(sync),
        MergeError::Member(member) => member_kind(member),
    }
}

fn device_join_kind(e: &DeviceJoinError) -> Kind {
    match e {
        DeviceJoinError::Open(open) => open_kind(open),
        DeviceJoinError::InAccount { .. } => Kind::Conflict,
        DeviceJoinError::NotAllowed { .. } => Kind::Forbidden,
        DeviceJoinError::Expired { .. } => Kind::PairingExpired,
        DeviceJoinError::NotCaughtUp(caught_up) => caught_up_kind(caught_up),
        DeviceJoinError::NotRequested
        | DeviceJoinError::NotAnInvitation { .. }
        | DeviceJoinError::Pairing { .. } => Kind::Validation,
    }
}

fn open_kind(e: &InitError) -> Kind {
    match e {
        InitError::Root(root) => root_kind(root),
        InitError::Config(config) => config_kind(config),
        InitError::DataDir { .. } => Kind::Io,
        InitError::SpaceId { .. } => Kind::Validation,
        InitError::KeyStoreUnavailable { .. } => Kind::NoKeyStore,
        InitError::KeyStoreAccessDenied { .. } => Kind::KeyStoreAccessDenied,
        InitError::Settings(_) => Kind::Validation,
        InitError::Database { .. } => Kind::Io,
        InitError::Storage { .. } => Kind::Io,
        // NXS_SESSION names a session that is not running on this device: a setting nxs refuses.
        InitError::NoSession { .. } => Kind::Validation,
        // Only the browser opens a database for pairing by name; nxs never asks for it.
        InitError::NotForPairing => Kind::Validation,
        InitError::MergeUnfinished { .. } => Kind::Conflict,
        InitError::Busy { .. } => Kind::DatabaseBusy,
    }
}

fn root_kind(e: &RootError) -> Kind {
    match e {
        RootError::NotFound { .. } => Kind::NoWorkspace,
        RootError::DataDirInside { .. } => Kind::Validation,
    }
}

fn config_kind(e: &ConfigError) -> Kind {
    match e.problem {
        Problem::AlreadyNamesSpace { .. } | Problem::AlreadyExists => Kind::Conflict,
        Problem::Io { .. } => Kind::Io,
        _ => Kind::Validation,
    }
}

/// A second coordination space is `conflict`: the file already names one, and nxs does not
/// overwrite it (NEX-104).
fn join_kind(e: &JoinError) -> Kind {
    match e {
        JoinError::Root(root) => root_kind(root),
        JoinError::Config(config) => config_kind(config),
        JoinError::OtherCoordination { .. } => Kind::Conflict,
        JoinError::OwnSpace { .. }
        | JoinError::CannotPlace { .. }
        | JoinError::CannotRemove { .. } => Kind::Validation,
    }
}

/// A name another repository holds is `conflict`, as a second coordination space is; a space the
/// device does not hold yet is `validation`, as for the member commands (NEX-99).
fn coordination_kind(e: &CoordinationError) -> Kind {
    if let Some(refusal) = nexus_flow_facade::coordination_wrong_space(e) {
        return wrong_space_kind(refusal);
    }
    match e {
        CoordinationError::File(join) => join_kind(join),
        CoordinationError::Open(open) => open_kind(open),
        CoordinationError::NameTaken { .. } => Kind::Conflict,
        CoordinationError::NotFound { .. } => Kind::NotFound,
        CoordinationError::Ambiguous { .. } => Kind::RepositoryNameAmbiguous,
        CoordinationError::Database { .. } => Kind::Io,
        CoordinationError::DefaultNeedsAPerson => Kind::Board("default_needs_a_person"),
        CoordinationError::Write(_)
        | CoordinationError::NoCheckout
        | CoordinationError::NotJoined
        | CoordinationError::SeveralHeld { .. }
        | CoordinationError::NotACoordination { .. }
        | CoordinationError::NotHeld { .. }
        | CoordinationError::NoName
        | CoordinationError::NotAName { .. } => Kind::Validation,
    }
}

fn member_kind(e: &MemberError) -> Kind {
    match e {
        MemberError::NotAdmin { .. }
        | MemberError::NotAllowed { .. }
        | MemberError::UnknownAccount { .. }
        | MemberError::FingerprintMismatch => Kind::Forbidden,
        MemberError::AlreadyMember { .. } | MemberError::TagHeld { .. } => Kind::Conflict,
        MemberError::NoFreeTag => Kind::NoFreeTag,
        MemberError::NotFound { .. } => Kind::NotFound,
        MemberError::Database { .. } => Kind::Io,
        MemberError::NotAnInvitation { .. }
        | MemberError::NotAMemberId { .. }
        | MemberError::NotATicket { .. }
        | MemberError::EmptyRole
        | MemberError::NotARoleName { .. }
        | MemberError::NoRoleFile { .. }
        | MemberError::NoWorkingTree { .. }
        | MemberError::NotATag { .. }
        | MemberError::NotHeld { .. }
        | MemberError::Invalid { .. } => Kind::Validation,
        MemberError::NotACoordination { .. } => Kind::NotACoordinationSpace,
        MemberError::WrongSpace(e) => wrong_space_kind(e),
    }
}

/// A key that could not be resolved or minted, as a ticket's would print.
fn key_kind(e: &KeyError) -> Kind {
    match e {
        KeyError::KeyNotFound { .. } => Kind::KeyNotFound,
        KeyError::AmbiguousKey { .. } => Kind::AmbiguousKey,
        KeyError::NotSynced { .. } => Kind::NotSynced,
        KeyError::NoTag { .. } => Kind::NoTag,
        KeyError::Database { .. } => Kind::Io,
        KeyError::NotHeld { .. } => Kind::Validation,
    }
}

fn ticket_kind(e: &TicketError) -> Kind {
    match e {
        TicketError::Key(KeyError::KeyNotFound { .. }) => Kind::KeyNotFound,
        TicketError::Key(KeyError::AmbiguousKey { .. }) => Kind::AmbiguousKey,
        TicketError::NotATicketSpace { .. } => Kind::NotATicketSpace,
        TicketError::WrongSpace(e) => wrong_space_kind(e),
        TicketError::Goal(e) => goal_kind(e),
        TicketError::GoalAlreadyServed { .. } => Kind::GoalAlreadyServed,
        TicketError::NoteNotFound { .. } | TicketError::NoReference { .. } => Kind::NotFound,
        TicketError::CloseNeedsWork { .. } => Kind::CloseNeedsWork,
        TicketError::CloseNeedsReplacement { .. } => Kind::CloseNeedsReplacement,
        TicketError::Key(KeyError::NotSynced { .. }) => Kind::NotSynced,
        TicketError::Key(KeyError::NoTag { .. }) => Kind::NoTag,
        TicketError::Key(KeyError::Database { .. }) | TicketError::Database { .. } => Kind::Io,
        _ => Kind::Validation,
    }
}

/// RFC 0014's codes for the board's own refusals, with the entry's state for a transition the rule
/// does not allow; a post's input that breaks a rule is `validation`, an entry the copy does not
/// hold `not_found`, and the rest what the module it came from gives.
fn board_kind(e: &BoardError) -> Kind {
    match e {
        BoardError::ChangeNeedsAPerson { .. }
        | BoardError::NotYourEntry { .. }
        | BoardError::ReadOnly
        | BoardError::GoalRequired
        | BoardError::TicketLinkInvalid { .. } => Kind::Board(e.code()),
        BoardError::TransitionNotAllowed { state, .. } => {
            Kind::BoardTransitionNotAllowed(state.as_str())
        }
        BoardError::GoalNotFound { .. } => Kind::GoalNotFound,
        BoardError::EntryNotFound { .. } => Kind::NotFound,
        BoardError::Repository(request) => request_kind(request),
        BoardError::Key(KeyError::AmbiguousKey { .. }) => Kind::AmbiguousKey,
        BoardError::Key(KeyError::NotSynced { .. }) => Kind::NotSynced,
        BoardError::Key(KeyError::NoTag { .. }) => Kind::NoTag,
        BoardError::Key(KeyError::KeyNotFound { .. }) => Kind::NotFound,
        BoardError::Key(KeyError::Database { .. }) | BoardError::Database { .. } => Kind::Io,
        BoardError::Ticket(ticket) => ticket_kind(ticket),
        BoardError::WrongSpace(e) => wrong_space_kind(e),
        _ => Kind::Validation,
    }
}

/// RFC 0005's codes; a key two goals hold, in one space or one in each, is RFC 0002's
/// `ambiguous_key`, and a consumer no repository record names `not_found`. A move back is RFC
/// 0013's `goal_move_is_one_way`, and a second move of a goal, or a rerun of a stopped one with
/// another consumer, `conflict`.
fn goal_kind(e: &GoalError) -> Kind {
    match e {
        GoalError::NoCoordinationSpace => Kind::NoCoordinationSpace,
        GoalError::GoalNotFound { .. } => Kind::GoalNotFound,
        GoalError::GoalChangeNeedsAPerson { .. } => Kind::GoalChangeNeedsAPerson,
        GoalError::TargetDateInvalid { .. } => Kind::TargetDateInvalid,
        GoalError::WrongSpace(e) => wrong_space_kind(e),
        GoalError::Key(KeyError::AmbiguousKey { .. }) | GoalError::AmbiguousGoal { .. } => {
            Kind::AmbiguousKey
        }
        GoalError::ConsumerNotFound { .. } => Kind::NotFound,
        GoalError::MoveIsOneWay(_) => Kind::GoalMoveIsOneWay,
        GoalError::AlreadyMoved { .. } | GoalError::MoveConsumerDiffers { .. } => Kind::Conflict,
        GoalError::Key(KeyError::NotSynced { .. }) => Kind::NotSynced,
        GoalError::Key(KeyError::NoTag { .. }) => Kind::NoTag,
        GoalError::Key(KeyError::Database { .. }) | GoalError::Database { .. } => Kind::Io,
        _ => Kind::Validation,
    }
}

/// A repository that left refuses a new request by its record's state: `conflict`, as a pm paired
/// already is refused. A role session may not run a request command: `forbidden` (NEX-99). A
/// request or repository the copy does not hold is `not_found`, and a goal RFC 0005's
/// `goal_not_found`. A move `nxs`'s rule does not allow is RFC 0009's
/// `request_transition_not_allowed`, and one without its reason `validation`.
fn request_kind(e: &RequestError) -> Kind {
    match e {
        RequestError::Repository(coordination) => coordination_kind(coordination),
        RequestError::RepositoryLeft { .. } | RequestError::ActingRepositoryLeft { .. } => {
            Kind::Conflict
        }
        RequestError::TransitionNotAllowed { .. } => Kind::RequestTransitionNotAllowed,
        RequestError::RoleSession { .. } => Kind::Forbidden,
        RequestError::RequestNotFound { .. } => Kind::NotFound,
        RequestError::GoalNotFound { .. } => Kind::GoalNotFound,
        RequestError::RepositoryGoal { .. } => Kind::Validation,
        RequestError::Ticket(ticket) => ticket_kind(ticket),
        RequestError::NotLinked { .. } => Kind::NotFound,
        RequestError::WrongSpace(e) => wrong_space_kind(e),
        RequestError::Key(KeyError::AmbiguousKey { .. }) => Kind::AmbiguousKey,
        RequestError::Key(KeyError::NotSynced { .. }) => Kind::NotSynced,
        RequestError::Key(KeyError::NoTag { .. }) => Kind::NoTag,
        RequestError::Key(KeyError::KeyNotFound { .. }) => Kind::NotFound,
        RequestError::Key(KeyError::Database { .. }) | RequestError::Database { .. } => Kind::Io,
        RequestError::Key(KeyError::NotHeld { .. })
        | RequestError::NotInGroup { .. }
        | RequestError::Missing { .. }
        | RequestError::TitleNotOneLine => Kind::Validation,
    }
}

/// The store's code for a write into the wrong kind of space, one per kind the write needs
/// (decided by the owner, NXS-225); `validation` for a refusal that carries none, such as a
/// collection the model does not name.
fn wrong_space_kind(e: &WrongSpace) -> Kind {
    match e.code() {
        Some("not_a_ticket_space") => Kind::NotATicketSpace,
        Some("not_a_repository_space") => Kind::NotARepositorySpace,
        Some("not_a_coordination_space") => Kind::NotACoordinationSpace,
        Some("space_kind_unknown") => Kind::SpaceKindUnknown,
        Some("not_a_factory_space") => Kind::NotAFactorySpace,
        _ => Kind::Validation,
    }
}

fn decision_kind(e: &DecisionError) -> Kind {
    match e {
        DecisionError::SupersedesUnknown { .. } | DecisionError::Unknown { .. } => Kind::NotFound,
        DecisionError::Database { .. } => Kind::Io,
        DecisionError::WrongSpace(e) => wrong_space_kind(e),
        _ => Kind::Validation,
    }
}

#[cfg(test)]
mod tests {
    use nexus_flow_facade::{
        DecisionError, Error, FactoryReadError, GoalError, InitError, MemberError, RequestError,
        SpaceId, SpaceKind, TicketError, WrongSpace,
    };

    use super::CliError;

    fn refusal(space: Option<SpaceKind>, belongs_in: &[SpaceKind]) -> WrongSpace {
        WrongSpace {
            collection: "decisionsDecision".to_owned(),
            space,
            belongs_in: belongs_in.to_vec(),
        }
    }

    fn printed(e: Error) -> &'static str {
        CliError::from(e).kind.as_str()
    }

    #[test]
    fn a_write_into_a_space_of_unknown_kind_prints_space_kind_unknown() {
        let e = refusal(None, &[SpaceKind::Repository]);

        assert_eq!(
            printed(Error::Decision(DecisionError::WrongSpace(e.clone()))),
            "space_kind_unknown"
        );
        assert_eq!(
            printed(Error::Member(MemberError::WrongSpace(e))),
            "space_kind_unknown"
        );
    }

    /// RFC 0013: a database that is no member of the factory space, such as a role session's,
    /// prints `factory_space_not_held`; a write into another kind of space where a factory space
    /// is needed prints `not_a_factory_space`.
    #[test]
    fn the_factory_s_refusals_print_their_codes() {
        let id: SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
        assert_eq!(
            printed(Error::Factory(FactoryReadError::SpaceNotHeld { space: id })),
            "factory_space_not_held"
        );
        assert_eq!(
            printed(Error::Factory(FactoryReadError::Database {
                message: "failed".to_owned()
            })),
            "io"
        );
        let e = refusal(Some(SpaceKind::Repository), &[SpaceKind::Factory]);
        assert_eq!(
            printed(Error::Decision(DecisionError::WrongSpace(e))),
            "not_a_factory_space"
        );
    }

    /// NXS-525: a keychain that refuses this build its keys prints its own kind, so an agent
    /// tells it from a machine with no key store; a key store that cannot be reached, a locked
    /// keychain among them, stays `no_key_store`.
    #[test]
    fn a_keychain_that_refuses_this_build_prints_key_store_access_denied() {
        let denied = InitError::KeyStoreAccessDenied {
            reason: "the keystore holds this database's keys but refuses them to this build"
                .to_owned(),
        };
        let unavailable = InitError::KeyStoreUnavailable {
            reason: "no platform keystore is reachable (the keychain is locked)".to_owned(),
        };

        assert_eq!(printed(Error::Open(denied)), "key_store_access_denied");
        assert_eq!(printed(Error::Open(unavailable)), "no_key_store");
    }

    #[test]
    fn a_refusal_without_a_code_falls_back_to_validation() {
        let e = refusal(Some(SpaceKind::Coordination), &[]);
        assert_eq!(e.code(), None);

        assert_eq!(
            printed(Error::Decision(DecisionError::WrongSpace(e))),
            "validation"
        );
    }

    #[test]
    fn a_wrong_kind_ticket_goal_or_request_write_prints_the_stores_code() {
        let ticket = WrongSpace {
            collection: "ticketsTicket".to_owned(),
            space: Some(SpaceKind::Coordination),
            belongs_in: vec![SpaceKind::Repository],
        };
        let goal = WrongSpace {
            collection: "goalsGoal".to_owned(),
            space: Some(SpaceKind::Repository),
            belongs_in: vec![SpaceKind::Coordination],
        };
        let request = WrongSpace {
            collection: "requestsRequest".to_owned(),
            space: None,
            belongs_in: vec![SpaceKind::Coordination],
        };

        assert_eq!(
            printed(Error::Ticket(TicketError::WrongSpace(ticket))),
            "not_a_ticket_space"
        );
        assert_eq!(
            printed(Error::Goal(GoalError::WrongSpace(goal))),
            "not_a_coordination_space"
        );
        assert_eq!(
            printed(Error::Request(RequestError::WrongSpace(request))),
            "space_kind_unknown"
        );
    }
}

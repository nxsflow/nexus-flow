//! A role session's member (RFC 0001, "Starting a role session", "Ending a session's member",
//! "The local data on disk").
//!
//! **Starting.** [`start`] creates the session's member as a sub-agent: its database in `db/` and
//! its key file `member.keys` in a new folder `sessions/<session id>/` of the data directory
//! (`crate::member_select::SessionFiles`), and returns its invitation, which holds its public
//! keys and nothing secret. pm adds it from that invitation (`nxs member add`). The session id is
//! drawn afresh, and the folder is claimed before the database is opened in it, so two sessions
//! never share one. `member` is the session member's own id (`Db::member()`), which its
//! invitation names and pm sees again once it adds the member (RFC 0001, R16).
//!
//! **Ending.** [`end`] deletes the session's folder once nothing would be lost with it. A session
//! with a relay setting of its own (`member.toml`, NXS-230) first leaves every space its member
//! holds, the ad-hoc space pm gave it included, and waits on that relay until every write, its
//! leaving included, is confirmed; a wait that times out refuses and keeps the folder, and a
//! later `end` carries on. A member that is the last admin of a space it holds leaves none of
//! them and is refused; an ad-hoc space `nxs member remove` deleted, which holds no marker and
//! no member but this one, is no longer held (NXS-374). A session without a relay setting has nothing to send its writes
//! through, so it is refused while it has unconfirmed writes or holds a space (NXS-310). Either
//! way, a write the relay refused keeps the session, since it exists only in its database, and
//! the database and keys are deleted through NoCentralDB's delete-database call, which refuses
//! while changes no relay confirmed remain (NXS-475).

use std::collections::hash_map::RandomState;
use std::fmt;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::Path;
use std::time::Duration;

use nocentraldb::{Db, OpenOptions, Role, Space};

use crate::challenge::Closed;
use crate::clock;
use crate::data_dir::DataDir;
use crate::id::{SessionId, SpaceId};
use crate::member_delete::{self, NotDeleted};
use crate::member_select::SessionFiles;
use crate::model;
use crate::open::InitError;
use crate::opened::Opened;
use crate::repo_root::RepoRoot;
use crate::space_marker::{self, Marked};
use crate::sync::{self, SpaceRefused, SyncError};

/// What `nxs session start` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// The session's id, the name of its folder, as `NXS_SESSION` names it.
    pub session: SessionId,
    /// The session member's id, 64 hex digits, as its invitation names it and as an admin sees
    /// it once it adds the member (`Db::member()`).
    pub member: String,
    /// The member's invitation (`ncdb-invite-…`): its public keys, without a certificate.
    pub invitation: String,
}

/// Why a session could not be started or ended.
#[derive(Debug)]
pub enum SessionError {
    /// The repository, the data directory or the session's database could not be opened.
    Open(InitError),
    /// The database is the device's member's, not a session's.
    NotASession,
    /// Deleting the database would lose writes: `unconfirmed` changes no relay has confirmed,
    /// or the removal of the member from the `spaces` spaces it holds, and no relay takes them.
    Unconfirmed { unconfirmed: u64, spaces: usize },
    /// The session's relay did not confirm its writes before the timeout: `unconfirmed` changes,
    /// its leaving included, over a relay connection that is `connection`. Its database and keys
    /// are kept. The relay refused `refused` other changes of its writes before the wait timed out
    /// (NXS-710); `dropping_refused` is whether the end was one that drops those
    /// ([`end_dropping_refused`]).
    NotConfirmed {
        unconfirmed: u64,
        connection: &'static str,
        refused: u64,
        dropping_refused: bool,
    },
    /// The session's relay refused `changes` of its writes, those of `spaces` among them, such as
    /// a relay that never knew its spaces: they exist only in the session's database, so its
    /// database and keys are kept (NXS-475).
    Refused {
        changes: u64,
        spaces: Vec<SpaceRefused>,
        /// Each refused change the spaces it holds a copy of list, in their order (NXS-477).
        listed: Vec<RefusedChange>,
    },
    /// NoCentralDB's delete-database call refused to delete the session's database after
    /// nexus-flow's own checks passed: it holds changes no relay confirmed, or it is still open.
    /// Its database and keys are kept; `message` is the SDK's (NXS-475).
    NotDeleted { message: String },
    /// The session's member is the last admin of these spaces it holds, so it may not leave
    /// them; it left none.
    LastAdmin { spaces: Vec<SpaceId> },
    /// The session is not waiting to be paired: it is a role session, or pm is paired already.
    NotWaiting { session: SessionId },
    /// The response is no pairing response, or not one for this session's member; nothing
    /// changed, and the session still waits to be paired.
    Pairing { message: String },
    /// pm's session still waits to be paired, so it has no certified invitation to print yet.
    Waiting { session: SessionId },
    /// A role session asked to be paired: pm adds it, and it is never paired (RFC 0011).
    RoleSession { session: SessionId },
    /// The relay holds no pairing mailbox for the account: no device of the account has followed
    /// its requests there yet (RFC 0011).
    NoMailbox,
    /// The account's mailbox record at the relay does not hold for its identity, so nothing was
    /// sealed; `message` is the SDK's.
    MailboxDoesNotHold { message: String },
    /// The SDK may not post the session's request: it syncs through no relay, or its request is
    /// open already; `message` is the SDK's.
    NotAllowed { session: SessionId, message: String },
    /// The person declined pm's request on a device of the account.
    Declined,
    /// pm's request is no longer open: `reason` says why, as NoCentralDB gave it, and is `None`
    /// when the wait's timeout ran out and withdrew it.
    Expired { reason: Option<Closed> },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Open(e) => e.fmt(f),
            SessionError::NotASession => f.write_str(
                "nxs runs as the device's member, which is no session to end; set NXS_SESSION to the session's id",
            ),
            SessionError::Unconfirmed {
                unconfirmed,
                spaces,
            } => write!(
                f,
                "the session's database was not deleted: {unconfirmed} unconfirmed, and still a member of {spaces} space(s), with no relay to send its writes and its removal through"
            ),
            SessionError::NotConfirmed {
                unconfirmed,
                connection,
                refused,
                dropping_refused,
            } => {
                write!(
                    f,
                    "the session's database and keys are kept: its relay did not confirm {unconfirmed} unconfirmed change(s) before the timeout, and the relay connection is {connection}"
                )?;
                match (refused, dropping_refused) {
                    (0, _) => {}
                    (n, true) => write!(f, ", and the relay refused {n} change(s)")?,
                    (n, false) => write!(
                        f,
                        ", and the relay refused {n} change(s); nxs session end --discard-refused drops those once the rest is confirmed or refused"
                    )?,
                }
                f.write_str("; run nxs session end again once the relay is reachable")
            }
            SessionError::Refused {
                changes,
                spaces,
                listed,
            } => {
                write!(f, "the session's database and keys are kept in place: its relay refused {changes} change(s) the session wrote, so they reached no other member and exist only in this session's database")?;
                for refused in spaces {
                    write!(
                        f,
                        "; space {}: {} refused, first with {}",
                        refused.space, refused.changes, refused.code
                    )?;
                }
                if !listed.is_empty() {
                    f.write_str("; the refused changes:")?;
                    for (i, change) in listed.iter().enumerate() {
                        let sep = if i == 0 { " " } else { ", " };
                        write!(
                            f,
                            "{sep}{} in space {} ({})",
                            change.change, change.space, change.code
                        )?;
                    }
                }
                f.write_str("; they stay readable as this session, so write again through a member the relay accepts what is to be kept of them, then nxs session end --discard-refused deletes the session and drops only these refused changes")
            }
            SessionError::NotDeleted { message } => write!(
                f,
                "the session's database and keys are kept: NoCentralDB refused to delete them, since they hold unconfirmed changes or the database is still open: {message}"
            ),
            SessionError::LastAdmin { spaces } => {
                f.write_str("the session's member left no space and its database and keys are kept: it is the last admin of ")?;
                for (i, space) in spaces.iter().enumerate() {
                    if i > 0 {
                        f.write_str(", ")?;
                    }
                    write!(f, "space {space}")?;
                }
                f.write_str(", and a space keeps an admin")
            }
            SessionError::NotWaiting { session } => write!(
                f,
                "session {session} is not waiting to be paired: only a session nxs session start --role pm --pairing started is, until its pairing completes"
            ),
            SessionError::Pairing { message } => write!(
                f,
                "the pairing was not completed, and the session still waits to be paired: {message}"
            ),
            SessionError::Waiting { session } => write!(
                f,
                "session {session} still waits to be paired, so it has no invitation yet: run nxs session complete-pairing <response> first"
            ),
            SessionError::RoleSession { session } => write!(
                f,
                "session {session} is a role session, which pm adds by its invitation and never pairs into the account: only pm's session, started with nxs session start --role pm --pairing, asks to be paired"
            ),
            SessionError::NoMailbox => f.write_str(
                "the relay holds no pairing mailbox for the account yet: open the requests once on a device of the account (nxs member requests, or manufakt.io's requests), then ask again",
            ),
            SessionError::MailboxDoesNotHold { message } => write!(
                f,
                "the account's pairing mailbox at the relay does not hold for its identity, so nothing was sent: {message}"
            ),
            SessionError::NotAllowed { session, message } => write!(
                f,
                "session {session} cannot post its pairing request: {message}"
            ),
            SessionError::Declined => f.write_str(
                "the person declined pm's pairing request on a device of the account; the session still waits to be paired",
            ),
            SessionError::Expired { reason } => write!(
                f,
                "pm's pairing request is no longer open: {}; the session still waits to be paired, so ask again",
                reason.map_or("the timeout ran out and withdrew it", Closed::clause)
            ),
        }
    }
}

impl std::error::Error for SessionError {}

impl From<InitError> for SessionError {
    fn from(e: InitError) -> Self {
        SessionError::Open(e)
    }
}

/// Starts a role session for the repository at or above `dir`, in the data directory `data`,
/// which must lie outside it: creates its member as a sub-agent and returns its invitation.
pub async fn start(dir: &Path, data: &DataDir) -> Result<Started, SessionError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let (session, member, invitation) = open_new(dir, data, Kind::SubAgent).await?;
    Ok(Started {
        session,
        member,
        invitation,
    })
}

/// The kind of member a new session's database is opened as.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    /// A role session, pm's sub-agent.
    SubAgent,
    /// pm, an agent waiting to be paired into the commissioner's account.
    PairingAgent,
}

/// Claims a new session's folder for the repository at or above `dir` in `data`, opens its
/// member's database there as `kind`, and returns the session and its member's invitation. pm's
/// folder gets its mark before the database is opened, and a database that cannot be opened
/// leaves no folder behind.
async fn open_new(
    dir: &Path,
    data: &DataDir,
    kind: Kind,
) -> Result<(SessionId, String, String), SessionError> {
    // pm's session in a checkout whose `nexus-flow.toml` names no space yet is rooted at the
    // checkout: it pairs before manufakt.io's page creates or picks the repository space (RFC 0012,
    // "A cloud session starts a project").
    let root = match RepoRoot::find(dir) {
        Ok(root) => root,
        Err(crate::repo_root::RootError::NotFound { .. }) if kind == Kind::PairingAgent => {
            RepoRoot::at(dir)
        }
        Err(e) => return Err(InitError::from(e).into()),
    };
    root.check_data_dir(data).map_err(InitError::from)?;
    let (session, files) = claim(data)?;
    let options = OpenOptions::new(model::LOCK);
    let options = match kind {
        Kind::SubAgent => options.sub_agent(),
        Kind::PairingAgent => {
            if let Err(error) = fs::write(&files.agent, b"") {
                let _ = fs::remove_dir_all(&files.folder);
                return Err(InitError::DataDir {
                    path: files.agent,
                    error,
                }
                .into());
            }
            options.pairing().agent()
        }
    };
    let options = options.path(&files.database).key_file(&files.keys);
    #[cfg(not(target_arch = "wasm32"))]
    if let Err(e) = crate::database_lock::before_open(&files.database) {
        let _ = fs::remove_dir_all(&files.folder);
        return Err(e.into());
    }
    let db = match Db::open(options).await {
        Ok(db) => db,
        Err(e) => {
            let _ = fs::remove_dir_all(&files.folder);
            return Err(InitError::from(e).into());
        }
    };
    let invitation = db.invitation().await.to_string();
    Ok((session, db.member().to_string(), invitation))
}

/// A new session's id and files, with its folder created: an id whose folder exists already is
/// drawn again.
fn claim(data: &DataDir) -> Result<(SessionId, SessionFiles), InitError> {
    let sessions = data.root().join("sessions");
    let failed = |error: io::Error| InitError::DataDir {
        path: sessions.clone(),
        error,
    };
    fs::create_dir_all(&sessions).map_err(failed)?;
    loop {
        let session: SessionId = draw().parse().expect("hex digits are a plain name");
        let files = SessionFiles::of(data, &session);
        match fs::create_dir(&files.folder) {
            Ok(()) => return Ok((session, files)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(failed(e)),
        }
    }
}

/// 16 lowercase hex digits from the process's randomly keyed hasher, over the time and the
/// process id. A session id names a folder; it is no secret.
fn draw() -> String {
    let mut hasher = RandomState::new().build_hasher();
    let nanos = clock::since_epoch().as_nanos();
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    format!("{:016x}", hasher.finish())
}

/// The invitation of the session whose member's database `opened` is, as `start` or
/// [`complete_pairing`] returned it: it is derived from the member's keys and database, so it can
/// be given again at any time. A role session's is its sub-agent invitation; pm's carries the
/// account's certificate once paired, and pm still waiting to be paired has none yet. The
/// device's member is no session.
pub async fn invitation(opened: &Opened) -> Result<Started, SessionError> {
    let session = opened.session().cloned().ok_or(SessionError::NotASession)?;
    let waiting = opened.session_files().is_some_and(|files| files.is_agent())
        && opened.db().account().identity().is_none();
    if waiting {
        return Err(SessionError::Waiting { session });
    }
    let invitation = opened.db().invitation().await.to_string();
    Ok(Started {
        session,
        member: opened.db().member().to_string(),
        invitation,
    })
}

/// What `nxs session end` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    /// The session that ended.
    pub session: SessionId,
    /// The refused changes that were dropped with the session's database: none, unless it was
    /// ended with [`end_dropping_refused`] (NXS-477).
    pub dropped: Vec<RefusedChange>,
}

/// A change of the session's member that its relay refused (NXS-477).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RefusedChange {
    /// The space the change was written in.
    pub space: SpaceId,
    /// The change's id.
    pub change: String,
    /// The relay's code for it, such as `not_allowed`; never the relay's own text.
    pub code: String,
}

/// Ends the session whose member's database `opened` is, and deletes its folder: its database
/// and key file. A session with a relay setting of its own first leaves every space its member
/// holds, and waits on that relay until its writes, its leaving included, are confirmed, for at
/// most `timeout`; a wait that times out refuses, and the folder is kept. A session without one
/// ends only while nothing would be lost. The device's member is no session to end.
pub async fn end(opened: Opened, timeout: Option<Duration>) -> Result<Ended, SessionError> {
    end_with(opened, timeout, Refusals::Keep).await
}

/// [`end`], except that changes the relay refused do not keep the session: they are dropped with
/// its database and listed in [`Ended::dropped`]. Every other change no relay confirmed still
/// keeps it, and the delete itself still refuses one (NXS-477).
pub async fn end_dropping_refused(
    opened: Opened,
    timeout: Option<Duration>,
) -> Result<Ended, SessionError> {
    end_with(opened, timeout, Refusals::Drop).await
}

/// What the changes the relay refused do to an `end`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Refusals {
    /// They keep the session, which is refused.
    Keep,
    /// They are dropped with the session's database.
    Drop,
}

async fn end_with(
    mut opened: Opened,
    timeout: Option<Duration>,
    refusals: Refusals,
) -> Result<Ended, SessionError> {
    let session = opened.session().cloned().ok_or(SessionError::NotASession)?;
    let files = opened.session_files().ok_or(SessionError::NotASession)?;
    if opened.relay().is_some() {
        leave(&opened).await?;
        // The wait for the relay writes nothing: other commands need not wait for it (NXS-668).
        #[cfg(not(target_arch = "wasm32"))]
        {
            crate::database_lock::stop_writing();
            opened.let_go();
        }
        sync::confirm(&mut opened, timeout)
            .await
            .map_err(|e| match e {
                SyncError::TimedOut(behind) => SessionError::NotConfirmed {
                    unconfirmed: behind.unconfirmed,
                    connection: behind.connection,
                    refused: opened.db().sync().current().refused,
                    dropping_refused: refusals == Refusals::Drop,
                },
                SyncError::Open(e) => SessionError::Open(e),
                e => unreachable!("a wait for confirmation ends in no {e:?}"),
            })?;
    }
    // The lock again for the end itself, which deletes the session's database.
    #[cfg(not(target_arch = "wasm32"))]
    let _held = crate::database_lock::hold(&files.database)?;
    let dropped = finish(opened, &files.folder, refusals).await?;
    Ok(Ended { session, dropped })
}

/// Leaves every space the member of `opened` holds. A member that is the last admin of one of
/// them may not leave it, so it is refused before it leaves any, and nothing is written.
async fn leave(opened: &Opened) -> Result<(), SessionError> {
    let held = held(opened).await?;
    let last: Vec<SpaceId> = held.iter().filter(|h| h.last_admin).map(|h| h.id).collect();
    if !last.is_empty() {
        return Err(SessionError::LastAdmin { spaces: last });
    }
    for h in held {
        h.space.leave().await.map_err(InitError::from)?;
    }
    Ok(())
}

/// A space the member is a current member of.
struct Held {
    id: SpaceId,
    space: Space,
    /// Whether the member is its only admin.
    last_admin: bool,
}

/// The spaces of nexus-flow's model the database holds a copy of and its member is still a
/// member of: the open ones and those beside them, such as the session's ad-hoc space. A space
/// it left is no longer one, nor is a space `nxs member remove` deleted: one that holds no
/// marker and no member but this one (NXS-374).
async fn held(opened: &Opened) -> Result<Vec<Held>, SessionError> {
    let mut held = Vec::new();
    for (id, space) in opened.copies().await.map_err(InitError::from)? {
        let members = space.members().list().await.map_err(InitError::from)?;
        let Some(me) = members.iter().find(|m| m.is_self) else {
            continue;
        };
        if members.len() == 1 && deleted(opened, &space).await? {
            continue;
        }
        let admins = members
            .iter()
            .filter(|m| m.role == Some(Role::Admin))
            .count();
        let last_admin = me.role == Some(Role::Admin) && admins == 1;
        held.push(Held {
            id,
            space,
            last_admin,
        });
    }
    Ok(held)
}

/// Whether the space `space` holds no marker, as a space `nxs member remove` deleted holds none.
async fn deleted(opened: &Opened, space: &Space) -> Result<bool, SessionError> {
    let marked = space_marker::read_held(opened, space)
        .await
        .map_err(InitError::from)?;
    Ok(marked == Marked::None)
}

/// The changes the relay refused of the member of `opened`, in all and in each space the
/// database holds a copy of, the spaces it left included. NoCentralDB beta.2 counts a refused
/// change no longer as unconfirmed (NOC-949), so it exists only in this database (NXS-475).
/// `Ok(None)` when there are none.
async fn refused(opened: &Opened) -> Result<Option<SessionError>, SessionError> {
    let changes = opened.db().sync().current().refused;
    let mut spaces = Vec::new();
    let mut listed = Vec::new();
    for (id, space) in opened.copies().await.map_err(InitError::from)? {
        let refused = space.status().current().refused;
        if let Some(first) = refused.first() {
            spaces.push(SpaceRefused {
                space: id,
                code: first.code.clone(),
                changes: refused.len() as u64,
            });
        }
        listed.extend(refused.into_iter().map(|r| RefusedChange {
            space: id,
            change: r.change.to_string(),
            code: r.code,
        }));
    }
    if changes == 0 && spaces.is_empty() {
        return Ok(None);
    }
    let counted = spaces.iter().map(|s| s.changes).sum();
    Ok(Some(SessionError::Refused {
        changes: changes.max(counted),
        spaces,
        listed,
    }))
}

/// Closes `opened` and deletes `folder`, which holds its database, unless something would be
/// lost: a write no relay has confirmed, or a space the member holds, whose leaving would be one.
/// A write the relay refused keeps it too, unless `refusals` drops it; then it returns the
/// refused changes it dropped. Any refusal deletes nothing.
async fn finish(
    opened: Opened,
    folder: &Path,
    refusals: Refusals,
) -> Result<Vec<RefusedChange>, SessionError> {
    // Unconfirmed first: a change the relay answers between the two reads turns from unconfirmed
    // into refused, so a count of none means the list read after it holds every refused change.
    let unconfirmed = opened.db().sync().current().unconfirmed;
    let dropped = match (refused(&opened).await?, refusals) {
        (None, _) => Vec::new(),
        (Some(refused), Refusals::Keep) => return Err(refused),
        (Some(SessionError::Refused { listed, .. }), Refusals::Drop) => listed,
        (Some(other), Refusals::Drop) => return Err(other),
    };
    let spaces = held(&opened).await?.len();
    if unconfirmed > 0 || spaces > 0 {
        return Err(SessionError::Unconfirmed {
            unconfirmed,
            spaces,
        });
    }
    // The member's only changes no relay confirmed are the refused ones now, and the SDK's
    // delete counts those as unconfirmed, so only an end that drops them discards.
    let discard = !dropped.is_empty();
    drop(opened);
    delete(&SessionFiles::in_folder(folder.to_path_buf()), discard).await?;
    Ok(dropped)
}

/// Deletes the closed session database of `files`, with its keys and its folder. The database
/// and its key file go through NoCentralDB's delete-database call. Unless `discard`, it never
/// discards: it refuses a database that reached a relay and holds changes no relay confirmed, or
/// one that is still open, and then nothing is deleted (NXS-475). With `discard`, which only an end
/// that drops the refused changes passes once the member has no other change no relay confirmed,
/// it deletes them (NXS-477).
async fn delete(files: &SessionFiles, discard: bool) -> Result<(), SessionError> {
    let deleted = match discard {
        false => member_delete::delete(&files.database, &files.keys).await,
        true => member_delete::delete_discarding(&files.database, &files.keys).await,
    };
    deleted.map_err(|e| match e {
        NotDeleted::Refused(message) => SessionError::NotDeleted { message },
        NotDeleted::Failed(e) => InitError::from(e).into(),
    })?;
    fs::remove_dir_all(&files.folder).map_err(|error| InitError::DataDir {
        path: files.folder.clone(),
        error,
    })?;
    Ok(())
}

mod pairing;

pub use pairing::{complete_pairing, start_pairing, PairingStarted};

#[cfg(not(target_arch = "wasm32"))]
mod request;

#[cfg(not(target_arch = "wasm32"))]
pub use request::{request as request_pairing, PairingEvent, PairingRequested, PairingWaiting};

#[cfg(test)]
mod tests;

#[cfg(test)]
mod relay_tests;

//! A role session's member (RFC 0001, "Starting a role session", "Ending a session's member",
//! "The local data on disk").
//!
//! **Starting.** [`start`] creates the session's member as a sub-agent: its database in `db/` and
//! its key file `member.keys` in a new folder `sessions/<session id>/` of the data directory
//! (`crate::member_select::SessionFiles`), and returns its invitation, which holds its public
//! keys and nothing secret. pm adds it from that invitation (`nxs member add`). The session id is
//! drawn afresh, and the folder is claimed before the database is opened in it, so two sessions
//! never share one. NoCentralDB beta.1 cannot say a sub-agent's member id before an admin adds
//! it, so `member` is `None` until it can (NEX-259).

use std::collections::hash_map::RandomState;
use std::fmt;
use std::fs;
use std::hash::{BuildHasher, Hasher};
use std::io;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use nocentraldb::{Db, OpenOptions};

use crate::data_dir::DataDir;
use crate::id::SessionId;
use crate::member_select::SessionFiles;
use crate::model;
use crate::open::InitError;
use crate::opened::Opened;
use crate::repo_root::RepoRoot;

/// What `nxs session start` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    /// The session's id, the name of its folder, as `NXS_SESSION` names it.
    pub session: SessionId,
    /// The session member's id; `None` while NoCentralDB cannot say it (NEX-259).
    pub member: Option<String>,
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
    /// The member's writes are not confirmed, and no relay takes them.
    Unconfirmed { unconfirmed: u64 },
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Open(e) => e.fmt(f),
            SessionError::NotASession => f.write_str("not a session"),
            SessionError::Unconfirmed { unconfirmed } => write!(f, "{unconfirmed}"),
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
    let root = RepoRoot::find(dir).map_err(InitError::from)?;
    root.check_data_dir(data).map_err(InitError::from)?;
    let (session, files) = claim(data)?;
    let options = OpenOptions::new(model::LOCK)
        .sub_agent()
        .path(&files.database)
        .key_file(&files.keys);
    let db = match Db::open(options).await {
        Ok(db) => db,
        Err(e) => {
            let _ = fs::remove_dir_all(&files.folder);
            return Err(InitError::from(e).into());
        }
    };
    let invitation = db.invitation().await.to_string();
    Ok(Started {
        session,
        member: None,
        invitation,
    })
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
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos());
    hasher.write_u128(nanos);
    hasher.write_u32(std::process::id());
    format!("{:016x}", hasher.finish())
}

/// What `nxs session end` prints.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Ended {
    pub session: SessionId,
}

/// Ends the session whose database `opened` is.
pub async fn end(_opened: Opened) -> Result<Ended, SessionError> {
    Err(SessionError::NotASession)
}

/// Deletes `folder` once nothing in `opened` is unconfirmed.
async fn finish(_opened: Opened, _folder: &Path) -> Result<(), SessionError> {
    Ok(())
}

#[cfg(test)]
mod tests;

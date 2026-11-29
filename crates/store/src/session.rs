//! A role session's member (RFC 0001, "Starting a role session", "Ending a session's member").

use std::fmt;
use std::path::Path;

use crate::data_dir::DataDir;
use crate::id::SessionId;
use crate::open::InitError;

/// What `nxs session start` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Started {
    pub session: SessionId,
    pub member: Option<String>,
    pub invitation: String,
}

/// Why a session could not be started or ended.
#[derive(Debug)]
pub enum SessionError {
    Open(InitError),
}

impl fmt::Display for SessionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SessionError::Open(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for SessionError {}

/// Starts a role session.
pub async fn start(_dir: &Path, _data: &DataDir) -> Result<Started, SessionError> {
    Err(SessionError::Open(InitError::Database {
        message: "not built".to_owned(),
    }))
}

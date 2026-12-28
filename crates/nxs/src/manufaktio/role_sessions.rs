//! The session grants pm confirmed, by member (RFC 0011, "Role sessions sign in on pm's grant";
//! NXS-463): `role-sessions.toml` in pm's session folder maps the member id of each role session pm
//! confirmed with `nxs sign-in --confirm <user_code> --member <member>` to the `session_id` the
//! broker gave, so `nxs member remove` revokes that grant (CEN-123). Only the pm that confirmed a
//! grant can revoke it, with its own token, and every one ends with pm's grant, so the file lives
//! and dies with pm's session folder.
//!
//! ```toml
//! [sessions]
//! "<member id>" = "<session_id>"
//! ```
//!
//! It is written like `sign-in.keys`: readable by the session's user alone, through a temporary
//! file renamed over it, under the lock on `sign-in.lock`.

use std::collections::BTreeMap;
use std::fs;
use std::io;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

use super::session::{locked_file, SessionSignIn};

/// What `role-sessions.toml` holds.
#[derive(Debug, Default, Serialize, Deserialize)]
struct RoleSessions {
    #[serde(default)]
    sessions: BTreeMap<String, String>,
}

impl SessionSignIn {
    /// `role-sessions.toml`.
    pub fn role_sessions(&self) -> PathBuf {
        self.folder().join("role-sessions.toml")
    }

    /// The session grant pm confirmed for `member`; `None` when it holds none.
    pub fn role_session(&self, member: &str) -> io::Result<Option<String>> {
        Ok(self.read_role_sessions()?.sessions.remove(member))
    }

    /// Keeps `session_id` as the session grant of `member`, over any it had.
    pub fn keep_role_session(&self, member: &str, session_id: &str) -> io::Result<()> {
        self.change_role_sessions(|kept| {
            kept.insert(member.to_owned(), session_id.to_owned());
        })
    }

    /// Forgets the session grant of `member`.
    pub fn forget_role_session(&self, member: &str) -> io::Result<()> {
        self.change_role_sessions(|kept| {
            kept.remove(member);
        })
    }

    fn change_role_sessions(
        &self,
        change: impl FnOnce(&mut BTreeMap<String, String>),
    ) -> io::Result<()> {
        let lock = locked_file(&self.lock())?;
        lock.lock()?;
        let mut kept = self.read_role_sessions()?;
        change(&mut kept.sessions);
        let text = toml::to_string(&kept).map_err(io::Error::other)?;
        self.replace(&self.role_sessions(), &text)
    }

    fn read_role_sessions(&self) -> io::Result<RoleSessions> {
        match fs::read_to_string(self.role_sessions()) {
            Ok(text) => toml::from_str(&text).map_err(io::Error::other),
            Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(RoleSessions::default()),
            Err(e) => Err(e),
        }
    }
}

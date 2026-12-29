//! The session grants pm confirmed, by member (RFC 0011, "Role sessions sign in on pm's grant";
//! NXS-463): `role-sessions.toml` in pm's session folder maps the member id of each role session pm
//! confirmed with `nxs sign-in --confirm <user_code> --member <member>` to the `session_id` the
//! broker gave, so `nxs member remove` revokes that grant (CEN-123). Only the pm that confirmed a
//! grant can revoke it, with its own token, and every one ends with pm's grant, so the file lives
//! and dies with pm's session folder.
//!
//! A confirmation without a member, such as a role session's first sign-in before pm added it, is
//! kept pending by the session's name until its grant ends at the latest:
//!
//! ```toml
//! [sessions]
//! "<member id>" = "<session_id>"
//!
//! [[pending]]
//! session_name = "nxs session coder NXS-42 on runner-7f3a"
//! session_id = "<session_id>"
//! expires_at = 1800000000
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
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pending: Vec<Pending>,
}

/// A session grant pm confirmed for no member yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Pending {
    pub session_name: String,
    pub session_id: String,
    /// When the grant ends at the latest, in seconds since the Unix epoch; `None` when the
    /// broker did not say.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<u64>,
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

    /// Keeps `pending`, a grant confirmed for no member yet, and drops the pending grants that
    /// ended by `now`.
    pub fn keep_pending_role_session(&self, pending: Pending, now: u64) -> io::Result<()> {
        self.change(|kept| {
            kept.pending
                .retain(|p| p.expires_at.is_none_or(|end| end > now));
            kept.pending.push(pending);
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
        self.change(|kept| change(&mut kept.sessions))
    }

    fn change(&self, change: impl FnOnce(&mut RoleSessions)) -> io::Result<()> {
        let lock = locked_file(&self.lock())?;
        lock.lock()?;
        let mut kept = self.read_role_sessions()?;
        change(&mut kept);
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

#[cfg(test)]
mod tests {
    use super::Pending;
    use crate::manufaktio::session::SessionSignIn;

    fn pending(id: &str, expires_at: Option<u64>) -> Pending {
        Pending {
            session_name: format!("nxs session coder on {id}"),
            session_id: id.to_owned(),
            expires_at,
        }
    }

    #[test]
    fn a_pending_grant_that_ended_is_dropped_when_another_is_kept() {
        let folder = std::env::temp_dir().join(format!("nxs-role-sessions-{}", std::process::id()));
        std::fs::create_dir_all(&folder).unwrap();
        let sign_in = SessionSignIn::in_folder(&folder);

        sign_in
            .keep_pending_role_session(pending("ended", Some(100)), 50)
            .unwrap();
        sign_in
            .keep_pending_role_session(pending("open", None), 60)
            .unwrap();
        sign_in
            .keep_pending_role_session(pending("later", Some(500)), 200)
            .unwrap();

        let kept = sign_in.read_role_sessions().unwrap().pending;
        std::fs::remove_dir_all(&folder).unwrap();
        let ids: Vec<_> = kept.iter().map(|p| p.session_id.as_str()).collect();
        assert_eq!(ids, ["open", "later"]);
    }
}

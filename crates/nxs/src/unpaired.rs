//! The errors of pm's session before it is paired (NXS-695). Such a session holds no account and
//! no space, so the two errors a command gives when it finds no space to read would send it the
//! wrong way: `no_workspace` names `nxs sync` and `nxs init`, and the `validation` error "does not
//! hold the space … yet" names `nxs sync`. In a pm session that is not paired yet, both say instead
//! that `nxs session request-pairing` comes first and `nxs sync` after it. The codes stay, and on
//! a person's device, in a role session and in a paired pm session the texts stay as they are.
//!
//! A session is pm's when its folder holds the mark `agent`, and it is not paired yet while its
//! database holds no account identity, as the store's own pairing calls tell it (RFC 0011). That
//! is read only for one of these two errors, from a database opened for reading, so a
//! `nxs session request-pairing` that holds the database's write lock in the background is not
//! waited for (NXS-668). A session whose state cannot be read keeps the text it had.

use nexus_flow_facade::{DataDir, Engine, SessionFiles, SessionId};

use crate::block_on::block_on;
use crate::error::Kind;

/// What an unpaired pm session is told in place of either error.
const NEXT: &str = "this pm session is not paired yet, so it holds no space to read: run nxs session request-pairing to join the person's account, then nxs sync, which brings the repository's space";

/// The end every "does not hold the space … yet" text shares, whichever record it read.
const NOT_HELD_END: &str = " yet; sync it with nxs sync first";

/// The text to print in place of `msg`, an error of `kind`, when the command ran as pm's session
/// before it is paired and the error is one of the two this module answers; `None` otherwise.
pub fn advised(kind: &Kind, msg: &str) -> Option<String> {
    (holds_no_space(kind, msg) && unpaired_pm_session()).then(|| NEXT.to_owned())
}

/// Whether the error says that the member has no space to read: no `nexus-flow.toml`, or a space
/// its database does not hold yet.
fn holds_no_space(kind: &Kind, msg: &str) -> bool {
    match kind {
        Kind::NoWorkspace => true,
        Kind::Validation => {
            msg.contains(" does not hold the space ") && msg.ends_with(NOT_HELD_END)
        }
        _ => false,
    }
}

/// Whether `NXS_SESSION` names pm's running session, and its database holds no account yet.
fn unpaired_pm_session() -> bool {
    let Some(id) = std::env::var("NXS_SESSION")
        .ok()
        .and_then(|v| v.parse::<SessionId>().ok())
    else {
        return false;
    };
    let Ok(data) = DataDir::from_env() else {
        return false;
    };
    let files = SessionFiles::of(&data, &id);
    if !(files.running() && files.is_agent()) {
        return false;
    }
    nexus_flow_facade::write_lock::reading();
    block_on(Engine::open_member()).is_ok_and(|engine| engine.account_identity().is_none())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_two_errors_of_a_missing_space_are_answered() {
        let held = "this device does not hold the space 5a5bab0a38dab02669e82c288bee4211 yet; sync it with nxs sync first";
        let database = "this database does not hold the space 5a5bab0a38dab02669e82c288bee4211 yet; sync it with nxs sync first";

        assert!(holds_no_space(
            &Kind::NoWorkspace,
            "no nexus-flow.toml in /x"
        ));
        assert!(holds_no_space(&Kind::Validation, held));
        assert!(holds_no_space(&Kind::Validation, database));
        assert!(!holds_no_space(&Kind::Validation, "a title is required"));
        assert!(!holds_no_space(&Kind::Conflict, held));
    }
}

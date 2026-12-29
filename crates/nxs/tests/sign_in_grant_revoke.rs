//! pm ends the grants of the role sessions it confirmed (RFC 0011, "Role sessions sign in on pm's
//! grant"; NXS-463, on central-infra's CEN-123):
//!
//! - `nxs sign-in --confirm <user_code> --member <member>` keeps the confirmation's `session_id`
//!   for that member in pm's session folder (`role-sessions.toml`, readable by pm's user alone),
//!   and prints the member with it;
//! - `nxs member remove <member>`, run as that pm, removes the member, then revokes its session
//!   grant: `POST <issuer>/oidc/agents/sessions/revoke` with `session_id` and pm's own access
//!   token. A 500 is tried again; a revocation that still fails does not undo or block the
//!   removal, and `session_revoked: false` reports it. A member pm holds no session grant for is
//!   removed as before, without `session_revoked`;
//! - pm's `nxs session end` revokes every session grant under its own with `all=true`.
//!
//! pm's session pairs into the device's account, the device adds it, pm signs in with a device
//! code and adds a coder session. The broker, the backend and the relay's gate are fakes
//! (`common/manufaktio.rs`, `common/manufaktio_agents.rs`); every test holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::fs;

use common::stdout;
use nxs::Outcome;
use session_sign_in::{env, ok, run, Setup};

/// pm's session paired, added, signed in to the staging stage and synced; a coder session pm
/// added, by its session and member id.
struct Added {
    s: Setup,
    role: String,
    member: String,
}

impl Added {
    fn new(test: &str) -> Added {
        let s = Setup::with_gate(test);
        let signed = ok(&s.device(&["sign-in", "--stage", "staging"]));
        assert_eq!(signed["account"], "kept", "{signed}");
        ok(&s.device(&["sync", "--timeout", "30"]));
        fs::create_dir_all(s.repo.join("factory/roles")).unwrap();
        fs::write(s.repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        fs::write(s.repo.join("factory/roles/coder.md"), "# Role: coder\n").unwrap();
        let paired = ok(&s.device(&["member", "pair", &s.pairing_request]));
        let response = paired["response"].as_str().unwrap();
        let completed = ok(&s.session(&["session", "complete-pairing", response]));
        let invitation = completed["invitation"].as_str().unwrap();
        ok(&s.device(&["member", "add", invitation, "--role", "pm"]));
        ok(&s.device(&["sync", "--timeout", "30"]));
        ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
        ok(&s.session(&["sign-in", "--device", "--wait"]));
        ok(&s.session(&["sync", "--timeout", "30"]));
        let started = ok(&s.device(&["session", "start"]));
        let role = started["session"].as_str().unwrap().to_owned();
        let invitation = started["invitation"].as_str().unwrap();
        let added = ok(&s.session(&["member", "add", invitation, "--role", "coder"]));
        let member = added["member"].as_str().unwrap().to_owned();
        Added { s, role, member }
    }

    fn role(&self, args: &[&str]) -> Outcome {
        run(
            &self.s.host,
            &self.s.base,
            &self.s.repo,
            Some(&self.role),
            args,
        )
    }

    /// The role session asks under pm's grant, and pm confirms its code for the member; the
    /// confirmation as pm printed it.
    fn confirmed(&self) -> serde_json::Value {
        let grant = ok(&self.s.session(&["sign-in", "--grant"]));
        let grant = grant["grant"].as_str().unwrap();
        let asked = ok(&self.role(&[
            "sign-in", "--device", "--grant", grant, "--stage", "staging",
        ]));
        let code = asked["user_code"].as_str().unwrap();
        ok(&self
            .s
            .session(&["sign-in", "--confirm", code, "--member", &self.member]))
    }

    fn pm_access(&self) -> String {
        let keys: serde_json::Value =
            serde_json::from_str(&fs::read_to_string(self.s.sign_in_keys()).unwrap()).unwrap();
        keys["access_token"].as_str().unwrap().to_owned()
    }

    fn live(&self, session_id: &str) -> bool {
        let state = self.s.fake.state.lock().unwrap();
        state.agents.sessions[session_id].live
    }

    fn revokes(&self) -> Vec<(Option<String>, std::collections::BTreeMap<String, String>)> {
        self.s.fake.state.lock().unwrap().agents.revokes.clone()
    }
}

#[test]
fn confirm_with_member_keeps_the_session_id_for_that_member_in_pm_s_folder() {
    let _env = env();
    let a = Added::new("grant-revoke-keep");

    let confirmed = a.confirmed();

    assert_eq!(confirmed["member"], a.member.as_str(), "{confirmed}");
    let session_id = confirmed["session_id"].as_str().unwrap();
    let kept = a.s.folder().join("role-sessions.toml");
    let text = fs::read_to_string(&kept).expect("role-sessions.toml");
    assert!(
        text.contains(&a.member) && text.contains(session_id),
        "{text}"
    );
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = fs::metadata(&kept).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600, "{mode:o}");
    }
}

#[test]
fn member_remove_revokes_the_session_grant_pm_confirmed_with_pm_s_token() {
    let _env = env();
    let a = Added::new("grant-revoke-remove");
    let confirmed = a.confirmed();
    let session_id = confirmed["session_id"].as_str().unwrap();

    let removed = ok(&a.s.session(&["member", "remove", &a.member]));

    assert_eq!(removed["member"], a.member.as_str());
    assert_eq!(removed["session_revoked"], true, "{removed}");
    let revokes = a.revokes();
    assert_eq!(revokes.len(), 1, "{revokes:?}");
    assert_eq!(revokes[0].0.as_deref(), Some(a.pm_access().as_str()));
    assert_eq!(revokes[0].1["session_id"], session_id);
    assert!(!a.live(session_id), "the session grant is still live");
    let kept = fs::read_to_string(a.s.folder().join("role-sessions.toml")).unwrap_or_default();
    assert!(!kept.contains(&a.member), "{kept}");
}

#[test]
fn a_revocation_that_fails_with_500_is_tried_again() {
    let _env = env();
    let a = Added::new("grant-revoke-retry");
    let confirmed = a.confirmed();
    a.s.fake.state.lock().unwrap().agents.revoke_failures = 2;

    let removed = ok(&a.s.session(&["member", "remove", &a.member]));

    assert_eq!(removed["session_revoked"], true, "{removed}");
    assert_eq!(a.revokes().len(), 3);
    assert!(!a.live(confirmed["session_id"].as_str().unwrap()));
}

#[test]
fn a_revocation_that_keeps_failing_does_not_block_the_removal_and_is_reported() {
    let _env = env();
    let a = Added::new("grant-revoke-fails");
    let confirmed = a.confirmed();
    a.s.fake.state.lock().unwrap().agents.revoke_failures = 100;

    let out = a.s.session(&["member", "remove", &a.member]);

    let removed = ok(&out);
    assert_eq!(removed["session_revoked"], false, "{}", stdout(&out));
    let members = ok(&a.s.session(&["member", "list"]));
    assert!(
        members
            .as_array()
            .unwrap()
            .iter()
            .all(|m| m["member"] != a.member.as_str()),
        "{members}"
    );
    assert!(a.live(confirmed["session_id"].as_str().unwrap()));
}

#[test]
fn a_member_pm_holds_no_session_grant_for_is_removed_without_a_revocation() {
    let _env = env();
    let a = Added::new("grant-revoke-none");

    let removed = ok(&a.s.session(&["member", "remove", &a.member]));

    assert!(removed.get("session_revoked").is_none(), "{removed}");
    assert!(a.revokes().is_empty());
}

#[test]
fn pm_s_session_end_revokes_every_session_grant_under_its_own() {
    let _env = env();
    let a = Added::new("grant-revoke-end");
    // Confirmed without --member, so removing the member revokes nothing; pm removes it, since
    // pm's session does not end while it is the last admin of the member's ad-hoc space.
    let grant = ok(&a.s.session(&["sign-in", "--grant"]));
    let grant = grant["grant"].as_str().unwrap();
    let asked = ok(&a.role(&[
        "sign-in", "--device", "--grant", grant, "--stage", "staging",
    ]));
    let code = asked["user_code"].as_str().unwrap();
    let confirmed = ok(&a.s.session(&["sign-in", "--confirm", code]));
    assert!(confirmed["member"].is_null(), "{confirmed}");
    ok(&a.s.session(&["member", "remove", &a.member]));
    assert!(a.revokes().is_empty());

    let ended = ok(&a.s.session(&["session", "end", "--timeout", "20"]));

    assert_eq!(ended["session"], a.s.session.as_str());
    let revokes = a.revokes();
    assert_eq!(revokes.len(), 1, "{revokes:?}");
    assert_eq!(revokes[0].1["all"], "true");
    assert!(!revokes[0].1.contains_key("session_id"));
    let bearer = revokes[0].0.clone().unwrap();
    assert!(bearer.starts_with("access"), "{bearer}");
    assert!(!a.live(confirmed["session_id"].as_str().unwrap()));
}

#[test]
fn a_session_member_removed_without_a_kept_grant_says_nothing_was_revoked() {
    let _env = env();
    let a = Added::new("grant-revoke-none-said");

    let out = a.s.session(&["member", "remove", &a.member, "--md"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let text = stdout(&out);
    assert!(text.contains("nothing was revoked"), "{text}");
    assert!(
        text.contains("12 hours") && text.contains("pm's grant"),
        "{text}"
    );
}

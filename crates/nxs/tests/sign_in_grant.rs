//! Role sessions sign in on pm's grant (RFC 0011, "Role sessions sign in on pm's grant"; NXS-463,
//! on central-infra's CEN-75 contract):
//!
//! 1. pm, signed in, runs `nxs sign-in --grant`: `GET <issuer>/oidc/agents/pm-grant` with its own
//!    access token, and prints `{stage, session, grant}`. Only pm runs it (`validation` in a role
//!    session), and only signed in (`sign_in_required`).
//! 2. The role session runs `nxs sign-in --device --grant <id>`: its own device authorization
//!    request as `nexus-flow-agent`, with `pm_grant=<id>`, printing the JSON of `--device`.
//! 3. pm runs `nxs sign-in --confirm <user_code>`: `POST <issuer>/oidc/agents/sessions/confirm`
//!    with `user_code` and its own access token, and prints `{stage, session, state: "confirmed",
//!    session_name, session_id}`. The broker's `session_limit_reached` is `too_many_sessions`,
//!    at the confirmation as at the role session's request; its `invalid_grant` is `forbidden`.
//! 4. The role session's `nxs sign-in --device --wait` keeps its own tokens.
//!
//! When pm's grant ends, the role session's refresh is refused, and its `sign_in_required` names
//! the way back: pm's new grant id and `--device --grant`, which pm confirms, not the person.
//!
//! The broker is a fake (`common/manufaktio.rs`, `common/manufaktio_agents.rs`); every test holds
//! [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use common::nxs;
use nxs::Outcome;
use session_sign_in::{env, error, ok, run, Setup};

/// pm's session signed in to the staging stage, whose relay is the fake's gate, and a role
/// session started beside it.
struct Lanes {
    s: Setup,
    role: String,
}

impl Lanes {
    fn new(test: &str) -> Lanes {
        let s = Setup::with_gate(test);
        ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
        ok(&s.session(&["sign-in", "--device", "--wait"]));
        let started = common::json(&nxs(&s.base, &s.repo, &["session", "start"]));
        let role = started["session"]
            .as_str()
            .expect("a role session")
            .to_owned();
        Lanes { s, role }
    }

    /// Runs `nxs <args>` as pm's session.
    fn pm(&self, args: &[&str]) -> Outcome {
        self.s.session(args)
    }

    /// Runs `nxs <args>` as the role session.
    fn role(&self, args: &[&str]) -> Outcome {
        run(
            &self.s.host,
            &self.s.base,
            &self.s.repo,
            Some(&self.role),
            args,
        )
    }

    /// pm's grant id, as `nxs sign-in --grant` prints it.
    fn grant(&self) -> String {
        ok(&self.pm(&["sign-in", "--grant"]))["grant"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// The role session asks under `grant`; its user code.
    fn ask(&self, grant: &str) -> String {
        let asked = ok(&self.role(&[
            "sign-in", "--device", "--grant", grant, "--stage", "staging",
        ]));
        asked["user_code"].as_str().unwrap().to_owned()
    }

    /// pm's access token, as its `sign-in.keys` holds it.
    fn pm_access(&self) -> String {
        let keys: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(self.s.sign_in_keys()).unwrap()).unwrap();
        keys["access_token"].as_str().unwrap().to_owned()
    }
}

#[test]
fn pm_prints_its_grant_id_fetched_with_its_own_access_token() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-id");

    let printed = ok(&l.pm(&["sign-in", "--grant"]));

    assert_eq!(printed["stage"], "staging");
    assert_eq!(printed["session"], l.s.session.as_str());
    let grant = printed["grant"].as_str().unwrap();
    assert_eq!(grant.len(), 43, "{printed}");
    let state = l.s.fake.state.lock().unwrap();
    assert_eq!(state.agents.grant_requests, vec![Some(l.pm_access())]);
    assert!(state.agents.pm_grants.contains_key(grant));
}

#[test]
fn grant_is_refused_in_a_role_session_and_without_a_sign_in() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-refused");

    let in_role = error(&l.role(&["sign-in", "--grant"]));
    assert_eq!(in_role["kind"], "validation", "{in_role}");
    assert!(in_role["msg"].as_str().unwrap().contains("pm"), "{in_role}");

    ok(&l.pm(&["sign-out"]));
    let signed_out = error(&l.pm(&["sign-in", "--grant"]));
    assert_eq!(signed_out["kind"], "sign_in_required", "{signed_out}");
    assert!(l
        .s
        .fake
        .state
        .lock()
        .unwrap()
        .agents
        .grant_requests
        .is_empty());
}

#[test]
fn the_role_session_asks_under_pm_s_grant_and_prints_its_code() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-ask");
    let grant = l.grant();

    let asked = ok(&l.role(&[
        "sign-in", "--device", "--grant", &grant, "--stage", "staging",
    ]));

    assert_eq!(asked["state"], "waiting");
    assert_eq!(asked["session"], l.role.as_str());
    assert!(asked["user_code"].as_str().is_some(), "{asked}");
    let state = l.s.fake.state.lock().unwrap();
    let request = state.device_requests.last().unwrap();
    assert_eq!(request["client_id"], "nexus-flow-agent");
    assert_eq!(request["pm_grant"], grant.as_str());
    assert!(
        request["session_name"].starts_with("nxs session"),
        "{request:?}"
    );
}

#[test]
fn pm_confirms_the_code_and_the_role_session_signs_in_with_its_own_tokens() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-confirm");
    let user_code = l.ask(&l.grant());

    let early = error(&l.role(&["sign-in", "--device", "--wait", "--timeout", "10"]));
    assert_eq!(early["kind"], "timeout", "{early}");

    let confirmed = ok(&l.pm(&["sign-in", "--confirm", &user_code]));

    assert_eq!(confirmed["stage"], "staging");
    assert_eq!(confirmed["session"], l.s.session.as_str());
    assert_eq!(confirmed["state"], "confirmed");
    let session_id = confirmed["session_id"].as_str().unwrap().to_owned();
    assert_eq!(session_id.len(), 43, "{confirmed}");
    assert!(confirmed["session_name"]
        .as_str()
        .unwrap()
        .starts_with("nxs session"));
    {
        let state = l.s.fake.state.lock().unwrap();
        let (bearer, form) = state.agents.confirms.last().unwrap();
        assert_eq!(bearer.as_deref(), Some(l.pm_access().as_str()));
        assert_eq!(form["user_code"], user_code);
    }

    let signed_in = ok(&l.role(&["sign-in", "--device", "--wait"]));
    assert_eq!(signed_in["state"], "signed_in");
    assert_eq!(signed_in["session"], l.role.as_str());
    let keys = std::fs::read_to_string(
        l.s.base
            .join("data/sessions")
            .join(&l.role)
            .join("sign-in.keys"),
    )
    .unwrap();
    assert!(
        !keys.contains(&l.pm_access()),
        "a token of pm's in the role session's file"
    );
}

#[test]
fn pm_cannot_confirm_a_code_the_broker_does_not_bind_to_its_grant() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-unknown-code");

    let err = error(&l.pm(&["sign-in", "--confirm", "WXYZ-0000"]));

    assert_eq!(err["kind"], "forbidden", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("invalid_grant"),
        "{err}"
    );
}

#[test]
fn a_confirmation_past_the_broker_s_cap_is_too_many_sessions() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-cap-confirm");
    let user_code = l.ask(&l.grant());
    l.s.fake.state.lock().unwrap().agents.limit = 0;

    let err = error(&l.pm(&["sign-in", "--confirm", &user_code]));

    assert_eq!(err["kind"], "too_many_sessions", "{err}");
    assert!(err["msg"].as_str().unwrap().contains("20"), "{err}");
}

#[test]
fn a_request_past_the_broker_s_cap_is_too_many_sessions() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-cap-device");
    let grant = l.grant();
    {
        let mut state = l.s.fake.state.lock().unwrap();
        state.agents.limit = 0;
        state.agents.limit_at_device = true;
    }

    let err = error(&l.role(&[
        "sign-in", "--device", "--grant", &grant, "--stage", "staging",
    ]));

    assert_eq!(err["kind"], "too_many_sessions", "{err}");
}

#[test]
fn a_request_under_a_grant_the_broker_does_not_know_is_forbidden_and_names_pm() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-unknown");

    let err = error(&l.role(&[
        "sign-in",
        "--device",
        "--grant",
        "AAAAunknown",
        "--stage",
        "staging",
    ]));

    assert_eq!(err["kind"], "forbidden", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nxs sign-in --grant"),
        "{err}"
    );
}

#[test]
fn once_pm_s_grant_ends_the_role_session_signs_in_again_under_the_new_one_pm_confirms() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-again");
    let first = l.grant();
    let code = l.ask(&first);
    ok(&l.pm(&["sign-in", "--confirm", &code]));
    ok(&l.role(&["sign-in", "--device", "--wait"]));

    l.s.fake.state.lock().unwrap().agents.end_pm_grants();
    l.s.fake.expire_access_tokens();
    let lapsed = error(&l.role(&["sync", "--timeout", "60"]));
    assert_eq!(lapsed["kind"], "sign_in_required", "{lapsed}");
    let msg = lapsed["msg"].as_str().unwrap();
    assert!(msg.contains("nxs sign-in --device --grant"), "{msg}");

    ok(&l.pm(&["sign-in", "--device", "--stage", "staging"]));
    ok(&l.pm(&["sign-in", "--device", "--wait"]));
    let second = l.grant();
    assert_ne!(first, second);
    let code = l.ask(&second);
    ok(&l.pm(&["sign-in", "--confirm", &code]));
    let again = ok(&l.role(&["sign-in", "--device", "--wait"]));

    assert_eq!(again["state"], "signed_in");
    let authorize = l.s.fake.token_requests_of("authorization_code");
    assert!(
        authorize.is_empty(),
        "the person was asked through a browser"
    );
}

#[test]
fn a_code_under_pm_s_grant_tells_the_role_session_to_hand_it_to_pm_not_the_person() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-markdown");
    let grant = l.grant();

    let out = l.role(&[
        "sign-in", "--device", "--grant", &grant, "--stage", "staging", "--md",
    ]);

    assert_eq!(out.code, 0, "{}", common::stdout(&out));
    let text = common::stdout(&out);
    assert!(text.contains("nxs sign-in --confirm"), "{text}");
    assert!(!text.contains("the person opens"), "{text}");
}

#[test]
fn a_confirmation_without_member_is_kept_pending_by_its_session_name_and_not_linked() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-pending");
    let user_code = l.ask(&l.grant());

    let confirmed = ok(&l.pm(&["sign-in", "--confirm", &user_code]));

    assert!(confirmed["member"].is_null(), "{confirmed}");
    assert_eq!(confirmed["linked"], false, "{confirmed}");
    let kept = std::fs::read_to_string(l.s.folder().join("role-sessions.toml")).unwrap();
    let session_id = confirmed["session_id"].as_str().unwrap();
    let session_name = confirmed["session_name"].as_str().unwrap();
    assert!(
        kept.contains(session_id) && kept.contains(session_name),
        "{kept}"
    );
}

#[test]
fn a_pm_whose_sign_in_ended_is_told_that_pm_must_sign_in_again() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-pm-ended");
    l.s.fake.state.lock().unwrap().agents.end_pm_grants();
    l.s.fake.expire_access_tokens();

    let err = error(&l.pm(&["sign-in", "--grant"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("pm must sign in again"),
        "{err}"
    );
}

#[test]
fn a_lapsed_role_session_names_its_grant_and_both_ways_back() {
    let _env = env();
    let l = Lanes::new("sign-in-grant-lapsed");
    let grant = l.grant();
    let code = l.ask(&grant);
    ok(&l.pm(&["sign-in", "--confirm", &code]));
    ok(&l.role(&["sign-in", "--device", "--wait"]));
    l.s.fake.state.lock().unwrap().refuse_refresh = true;
    l.s.fake.expire_access_tokens();

    let err = error(&l.role(&["sync", "--timeout", "60"]));

    let msg = err["msg"].as_str().unwrap();
    assert!(
        msg.contains(&format!("nxs sign-in --device --grant {grant}")),
        "{msg}"
    );
    assert!(
        msg.contains("12 hours") && msg.contains("new grant id"),
        "{msg}"
    );
}

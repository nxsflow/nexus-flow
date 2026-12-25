//! `nxs session request-pairing` when the device code it asked for ends without a sign-in
//! (NXS-631): a session that holds no sign-in asks for a device code as `nxs sign-in --device`
//! does and waits for it in the same loop, and when the code lapses, the person cancels it or the
//! broker refuses a person who is not a member of manufakt.io, the error names the command the
//! person ran, `nxs session request-pairing`, with the `--stage` they gave, never
//! `nxs sign-in --device`.
//!
//! The broker is the fake of `common/manufaktio.rs`. Every test of this file holds [`env`] while
//! it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/page.rs"]
mod page;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::path::Path;
use std::process::Command;

use page::ORIGIN;
use serde_json::Value;
use session_sign_in::{env, Setup};

/// central-infra's `error_description` for a person without `manufaktio:member` (CEN-119).
const NOT_A_MEMBER: &str =
    "access_denied|account is not a member of the group required by the client";

/// A setup whose checkout has the origin [`ORIGIN`] and whose pm session holds no sign-in, with
/// the broker's polls answering `answers`.
fn not_signed_in(test: &str, answers: &[&'static str]) -> Setup {
    let s = Setup::with_account(test);
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(&s.repo)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    if !Path::new(&s.repo).join(".git").exists() {
        git(&["init", "-q"]);
    }
    git(&["remote", "add", "origin", ORIGIN]);
    s.fake.state.lock().unwrap().device_answers = answers.iter().copied().collect();
    s
}

/// The error of a run that failed after its `open` line, the last of its JSON lines.
fn error(out: &nxs::Outcome) -> Value {
    assert_eq!(out.code, 1, "{}", common::stdout(out));
    let last = common::stdout(out)
        .lines()
        .last()
        .unwrap_or_default()
        .to_owned();
    let line: Value = serde_json::from_str(&last).unwrap();
    line["error"].clone()
}

/// The error message, which names the command to run again and not `nxs sign-in --device`.
fn advice(err: &Value) -> &str {
    let msg = err["msg"].as_str().unwrap();
    assert!(!msg.contains("nxs sign-in"), "{err}");
    msg
}

#[test]
fn a_code_that_lapses_advises_request_pairing_with_the_stage_given() {
    let _env = env();
    let s = not_signed_in("request-pairing-code-lapses", &["expired_token"]);

    let err = error(&s.session(&["session", "request-pairing", "--stage", "staging"]));

    assert_eq!(err["kind"], "sign_in_expired");
    assert!(
        advice(&err).ends_with("run nxs session request-pairing --stage staging again"),
        "{err}"
    );
}

#[test]
fn a_code_that_lapses_without_a_stage_given_advises_request_pairing_alone() {
    let _env = env();
    let s = not_signed_in("request-pairing-code-lapses-no-stage", &["expired_token"]);

    let err = error(&s.session(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "sign_in_expired");
    assert!(
        advice(&err).ends_with("run nxs session request-pairing again"),
        "{err}"
    );
}

#[test]
fn a_cancelled_code_advises_request_pairing() {
    let _env = env();
    let s = not_signed_in("request-pairing-code-denied", &["access_denied"]);

    let err = error(&s.session(&["session", "request-pairing", "--stage", "staging"]));

    assert_eq!(err["kind"], "sign_in_denied");
    assert!(
        advice(&err).contains("run nxs session request-pairing --stage staging"),
        "{err}"
    );
}

#[test]
fn a_person_who_is_not_a_member_is_advised_to_run_request_pairing_once_they_are() {
    let _env = env();
    let s = not_signed_in("request-pairing-not-a-member", &[NOT_A_MEMBER]);

    let err = error(&s.session(&["session", "request-pairing", "--stage", "staging"]));

    assert_eq!(err["kind"], "forbidden");
    let msg = advice(&err);
    assert!(msg.contains("manufaktio:member"), "{err}");
    assert!(
        msg.contains("run nxs session request-pairing --stage staging"),
        "{err}"
    );
}

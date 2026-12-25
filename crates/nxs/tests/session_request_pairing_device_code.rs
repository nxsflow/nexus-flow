//! `nxs session request-pairing` when the device code it asked for ends without a sign-in
//! (NXS-631): a session that holds no sign-in asks for a device code as `nxs sign-in --device`
//! does and waits for it in the same loop, and when the code lapses, the person cancels it or the
//! broker refuses a person who is not a member of manufakt.io, the error names the command the
//! person ran, `nxs session request-pairing`, with the `--stage` they gave, never
//! `nxs sign-in --device`. So does a `--timeout` that runs out while the code waits, and a key
//! file `sign-in.key` that is missing, no key or another key than the code's.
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

use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::process::Command;

use page::ORIGIN;
use serde_json::Value;
use session_sign_in::{env, ok, run_to, Setup};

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

#[test]
fn a_timeout_that_runs_out_while_the_code_waits_advises_request_pairing() {
    let _env = env();
    let s = not_signed_in(
        "request-pairing-code-timeout",
        &["authorization_pending"; 3],
    );

    let err = error(&s.session(&[
        "session",
        "request-pairing",
        "--stage",
        "staging",
        "--timeout",
        "12",
    ]));

    assert_eq!(err["kind"], "timeout");
    assert!(
        advice(&err).ends_with("run nxs session request-pairing --stage staging again"),
        "{err}"
    );
}

/// `sign-in.key`, the key the session's code is bound to.
fn key_file(s: &Setup) -> PathBuf {
    s.folder().join("sign-in.key")
}

/// The lines a run writes, kept, with `then` run once on the first, the `open` line, before the
/// run goes on to wait for its code.
struct OnOpen<F: FnMut()>(Vec<u8>, Option<F>);

impl<F: FnMut()> Write for OnOpen<F> {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.extend_from_slice(buf);
        if self.0.contains(&b'\n') {
            if let Some(mut then) = self.1.take() {
                then();
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The error of `nxs session request-pairing --stage staging` when `break_key` changes the
/// session's key file once the code was asked for.
fn with_the_key_broken(s: &Setup, break_key: impl FnMut()) -> Value {
    let args = ["session", "request-pairing", "--stage", "staging"];
    let mut out = OnOpen(Vec::new(), Some(break_key));
    let outcome = run_to(&s.host, &s.base, &s.repo, Some(&s.session), &args, &mut out);
    assert_eq!(outcome.code, 1, "{}", common::stdout(&outcome));
    let text = String::from_utf8(out.0).unwrap() + &common::stdout(&outcome);
    let last = text.lines().last().unwrap_or_default().to_owned();
    let line: Value = serde_json::from_str(&last).unwrap();
    line["error"].clone()
}

#[test]
fn a_missing_key_advises_request_pairing() {
    let _env = env();
    let s = not_signed_in("request-pairing-key-missing", &[]);

    let err = with_the_key_broken(&s, || std::fs::remove_file(key_file(&s)).unwrap());

    assert_eq!(err["kind"], "sign_in_required");
    assert!(
        advice(&err).ends_with("run nxs session request-pairing --stage staging"),
        "{err}"
    );
}

#[test]
fn a_key_file_that_holds_no_key_advises_request_pairing() {
    let _env = env();
    let s = not_signed_in("request-pairing-key-garbled", &[]);

    let err = with_the_key_broken(&s, || std::fs::write(key_file(&s), "not a key").unwrap());

    assert_eq!(err["kind"], "sign_in_required");
    assert!(
        advice(&err).ends_with("run nxs session request-pairing --stage staging"),
        "{err}"
    );
}

#[test]
fn another_key_than_the_codes_advises_request_pairing() {
    let _env = env();
    let s = not_signed_in("request-pairing-key-foreign", &[]);
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    let foreign = std::fs::read_to_string(key_file(&s)).unwrap();

    let err = with_the_key_broken(&s, || std::fs::write(key_file(&s), &foreign).unwrap());

    assert_eq!(err["kind"], "sign_in_required");
    assert!(
        advice(&err).ends_with("run nxs session request-pairing --stage staging"),
        "{err}"
    );
}

//! `nxs session request-pairing [--timeout <seconds>]` with `[sync] account` in the repository's
//! `nexus-flow.toml` (RFC 0011, "Joining the person's account without a scan"; NXS-575): pm's
//! session, signed in to manufakt.io, takes the person's account identity from that file, never
//! from the sign-in, posts its invitation to that account's pairing mailbox at the stage's relay,
//! and prints JSON lines after the link of manufakt.io's page (NXS-606): `waiting` with the account
//! and when the request lapses, `challenged` with the two words at the positions a device of the
//! account drew (NoCentralDB 0.7, NXS-578), `paired` with its certified invitation, then `confirm`
//! with the account's fingerprint words, numbered, which the person checks with `nxs account
//! confirm-session` on a device of the account. A sign-in that names another account than the
//! file is `forbidden`, before anything is posted. A relay without the account's mailbox is
//! `not_found`, a backend that knows no account `not_found` too, and a role session or no session
//! at all `validation`. The page's side is in `session_request_pairing_page.rs`.
//!
//! The broker, the backend and the relay's gate are fakes (`common/manufaktio.rs`), in front of
//! NoCentralDB's test relay; every test of this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::fs;
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, options};
use manufaktio::Known;
use nexus_flow_facade::{
    set_relay, Engine, MemberKind, PairingKind, PairingRequest, PairingRequests,
};
use serde_json::Value;
use session_sign_in::{env, error, ok, run, run_to, Setup};
use std::process::Command;

/// How long the relay may take before a test fails.
const WAIT: Duration = Duration::from_secs(30);

/// An account identity the test relay holds no mailbox for.
const IDENTITY: &str = "abababababababababababababababababababababababababababababababab";

/// A generated account identity, 64 lowercase hex digits, of no account the test relay holds.
fn generated_identity() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).unwrap();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// Writes `identity` as `[sync] account` into the repository's `nexus-flow.toml`, as the owner
/// commits it.
fn commit_account(repo: &Path, identity: &str) {
    let file = repo.join("nexus-flow.toml");
    let text = fs::read_to_string(&file).unwrap();
    let line = format!("account = \"{identity}\"\n");
    let edited = match text.find("[sync]\n") {
        Some(at) => {
            let end = at + "[sync]\n".len();
            format!("{}{line}{}", &text[..end], &text[end..])
        }
        None => format!("{text}\n[sync]\n{line}"),
    };
    fs::write(&file, edited).unwrap();
}

/// Gives the setup's checkout a remote `origin` on a forge, which manufakt.io's link, printed on
/// every run, names.
fn set_origin(repo: &Path) {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    if !repo.join(".git").exists() {
        git(&["init", "-q"]);
    }
    git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/example-org/example-repo.git",
    ]);
}

/// The error a run ended with: its last line, after the link's `open` line.
fn last_error(out: &nxs::Outcome) -> Value {
    let text = common::stdout(out);
    assert_eq!(out.code, 1, "{text}");
    let last = text.lines().last().unwrap_or_default();
    serde_json::from_str::<Value>(last).unwrap()["error"].clone()
}

/// The identity of the setup's device's account.
fn device_identity(s: &Setup) -> String {
    ok(&s.device(&["account", "identity"]))["account_identity"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A setup whose device holds the account its backend knows, with that account committed in
/// `nexus-flow.toml` and pm's session signed in to the staging stage.
fn committed(test: &str) -> Setup {
    let s = Setup::with_account(test);
    set_origin(&s.repo);
    commit_account(&s.repo, &device_identity(&s));
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s
}

/// pm's session signed in to the staging stage, whose relay is the fake's gate, with a backend
/// that knows the person's account `IDENTITY`, which `nexus-flow.toml` names too.
fn signed_in(test: &str) -> Setup {
    let s = Setup::with_gate(test);
    set_origin(&s.repo);
    commit_account(&s.repo, IDENTITY);
    s.fake.state.lock().unwrap().known = Known::Identity(IDENTITY.to_owned());
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s
}

#[test]
fn a_relay_without_the_accounts_mailbox_is_not_found_and_says_to_open_the_requests_once() {
    let _env = env();
    let s = signed_in("session-request-pairing-no-mailbox");

    let outcome = s.session(&["session", "request-pairing", "--timeout", "3"]);
    assert!(
        common::stdout(&outcome).contains("\"state\":\"mailbox_awaited\""),
        "the session asked again until the run ended: {}",
        common::stdout(&outcome)
    );
    let err = last_error(&outcome);

    assert_eq!(err["kind"], "not_found", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nxs member requests"),
        "{err}"
    );
    let methods = s.fake.methods();
    assert!(
        methods.iter().any(|m| m == "relayApi.accountIdentity"),
        "{methods:?}"
    );
}

#[test]
fn a_backend_that_knows_no_account_is_not_found_and_says_a_device_signs_in_first() {
    let _env = env();
    let s = signed_in("session-request-pairing-no-account");
    s.fake.state.lock().unwrap().known = Known::Unknown;

    let err = last_error(&s.session(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "not_found", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nxs sign-in"),
        "{err}"
    );
}

#[test]
fn a_sign_in_that_names_another_account_than_the_committed_one_is_refused_and_posts_nothing() {
    let _env = env();
    let s = Setup::with_account("session-request-pairing-other-account");
    set_origin(&s.repo);
    // The backend names the device's account; the committed file names another one.
    commit_account(&s.repo, &generated_identity());
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let err = last_error(&s.session(&["session", "request-pairing", "--timeout", "30"]));

    assert_eq!(err["kind"], "forbidden", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nexus-flow.toml"),
        "{err}"
    );
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("\"Sign in with another account\""),
        "says how to go on: {err}"
    );
    thread::sleep(Duration::from_secs(1));
    assert!(
        requests.open().is_empty(),
        "nothing was posted to the account the sign-in names"
    );
}

#[test]
fn signed_in_with_another_account_the_advised_sign_out_lets_the_next_run_ask_the_projects_account()
{
    let _env = env();
    let s = Setup::with_account("session-request-pairing-other-account-again");
    set_origin(&s.repo);
    commit_account(&s.repo, &device_identity(&s));
    let project = device_identity(&s);
    // The person confirms the session's sign-in with another account of theirs.
    s.fake.state.lock().unwrap().known = Known::Identity(generated_identity());
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();
    let err = last_error(&s.session(&["session", "request-pairing", "--timeout", "30"]));
    assert_eq!(err["kind"], "forbidden", "{err}");
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("run nxs sign-out, then nxs session request-pairing again"),
        "{err}"
    );

    // What the text advises: sign the session out, run it again, and sign in with the project's
    // account on the page, which confirms the new run's code.
    ok(&s.session(&["sign-out"]));
    s.fake.state.lock().unwrap().known = Known::Identity(project);
    let (outcome, written) = request_pairing(&s, &["--timeout", "30"], |first, _| {
        assert_eq!(first["state"], "signed_in", "a new sign-in: {first}");
        assert_eq!(
            open_once(&requests, 1).len(),
            1,
            "the request reached the project's account"
        );
        assert!(
            nxs::interrupt::ask(SIGINT),
            "the waiting run holds the signal"
        );
    });

    let err = error(&outcome);
    assert_eq!(err["kind"], "pairing_expired", "{err} {written:?}");
}

#[test]
fn a_role_session_is_refused_with_validation() {
    let _env = env();
    let s = Setup::with_gate("session-request-pairing-role");
    let started = ok(&s.device(&["session", "start"]));
    let role = started["session"].as_str().unwrap();

    let err = error(&run(
        &s.host,
        &s.base,
        &s.repo,
        Some(role),
        &["session", "request-pairing"],
    ));

    assert_eq!(err["kind"], "validation", "{err}");
}

#[test]
fn outside_a_session_it_is_refused_with_validation() {
    let _env = env();
    let s = Setup::with_gate("session-request-pairing-device");

    let err = error(&s.device(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "validation", "{err}");
}

/// Hands each line `nxs` writes to the test as it comes.
struct Lines(Sender<Value>, Vec<u8>);

impl Write for Lines {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.1.extend_from_slice(buf);
        while let Some(end) = self.1.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.1.drain(..=end).collect();
            let _ = self
                .0
                .send(serde_json::from_slice(&line).expect("a JSON line"));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The device of the setup's account, following its pairing mailbox on the relay behind the gate.
fn device(s: &Setup) -> Engine {
    let setup = options(&s.base.join("data"));
    set_relay(&setup, &s.relay().url().parse().unwrap()).unwrap();
    block_on(Engine::open_with(&s.repo, setup)).unwrap()
}

/// The open requests once there are `count` of them.
fn open_once(requests: &PairingRequests<'_>, count: usize) -> Vec<PairingRequest> {
    let until = Instant::now() + WAIT;
    loop {
        let open = requests.open();
        if open.len() == count || Instant::now() >= until {
            return open;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// Runs `nxs session request-pairing <args>` as pm's session on a thread, while `answer` acts on
/// the device with the `waiting` line; gives the outcome and every line it wrote after the link's
/// `open` line.
fn request_pairing(
    s: &Setup,
    args: &[&str],
    answer: impl FnOnce(&Value, &Receiver<Value>),
) -> (nxs::Outcome, Vec<Value>) {
    let (sender, lines) = mpsc::channel();
    let mut argv = vec!["session", "request-pairing"];
    argv.extend_from_slice(args);
    thread::scope(|scope| {
        let running = scope.spawn(|| {
            let mut out = Lines(sender, Vec::new());
            run_to(&s.host, &s.base, &s.repo, Some(&s.session), &argv, &mut out)
        });
        let open = lines.recv_timeout(WAIT).expect("the link's open line");
        assert_eq!(open["state"], "open", "{open}");
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        answer(&waiting, &lines);
        let outcome = running.join().unwrap();
        let mut written = vec![waiting];
        written.extend(lines.try_iter());
        (outcome, written)
    })
}

#[test]
fn a_device_of_the_account_accepts_and_pm_prints_paired_with_its_certified_invitation() {
    let _env = env();
    let s = committed("session-request-pairing-paired");
    let account_words = device(&s).account_fingerprint_words().unwrap();
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |_, lines| {
        let open = open_once(&requests, 1);
        assert_eq!(open.len(), 1, "{open:?}");
        assert_eq!(open[0].kind(), PairingKind::Agent);
        let positions = block_on(open[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        assert_eq!(challenged["state"], "challenged", "{challenged}");
        assert_eq!(challenged["positions"], serde_json::json!(positions));
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        block_on(requests.accept(&open[0], typed)).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    assert_eq!(
        lines.len(),
        3,
        "the challenged line was read above: {lines:?}"
    );
    let waiting = &lines[0];
    assert_eq!(waiting["session"], s.session.as_str());
    assert_eq!(waiting["state"], "waiting");
    assert!(
        waiting["until"].as_str().unwrap().ends_with('Z'),
        "{waiting}"
    );
    let mut keys: Vec<&str> = waiting
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["account_identity", "session", "state", "until"]);
    let paired = &lines[1];
    assert_eq!(paired["session"], s.session.as_str());
    assert_eq!(paired["state"], "paired");
    let invitation = paired["invitation"].as_str().unwrap();
    assert!(invitation.starts_with("ncdb-invite-"), "{paired}");
    let confirm = &lines[2];
    assert_eq!(confirm["session"], s.session.as_str());
    assert_eq!(confirm["state"], "confirm");
    let shown: Vec<(u64, &str)> = confirm["account_words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| (w["position"].as_u64().unwrap(), w["word"].as_str().unwrap()))
        .collect();
    let expected: Vec<(u64, &str)> = account_words
        .iter()
        .enumerate()
        .map(|(i, w)| (i as u64 + 1, w.as_str()))
        .collect();
    assert_eq!(
        shown, expected,
        "the session shows its account's words, numbered"
    );
    assert!(
        confirm["next"]
            .as_str()
            .unwrap()
            .contains("nxs account confirm-session"),
        "{confirm}"
    );
    drop(requests);
    // With pm's role file in the working tree, the accept added pm to its spaces (NOC-1004).
    let members = block_on(device.members()).unwrap();
    let added = members
        .iter()
        .find(|m| m.member == paired["member"].as_str().unwrap())
        .unwrap_or_else(|| panic!("the device added pm on the accept: {members:?}"));
    assert_eq!(added.kind, MemberKind::Agent);
    assert_eq!(added.role.as_deref(), Some("pm"));
}

#[test]
fn a_declined_request_prints_waiting_and_fails_with_pairing_declined() {
    let _env = env();
    let s = committed("session-request-pairing-declined");
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &[], |_, _| {
        let open = open_once(&requests, 1);
        block_on(requests.decline(&open[0])).unwrap();
    });

    assert_eq!(lines[0]["state"], "waiting");
    assert_eq!(error(&outcome)["kind"], "pairing_declined");
}

#[test]
fn a_timeout_that_runs_out_withdraws_the_request_and_fails_with_pairing_expired() {
    let _env = env();
    let s = committed("session-request-pairing-expired");
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "1"], |_, _| {
        assert_eq!(open_once(&requests, 1).len(), 1);
    });

    assert_eq!(lines[0]["state"], "waiting");
    assert_eq!(error(&outcome)["kind"], "pairing_expired");
    assert!(
        open_once(&requests, 0).is_empty(),
        "the request was withdrawn"
    );
}

/// SIGINT's number, which [`nxs::interrupt::ask`] takes as the signal handler gives it.
const SIGINT: i32 = 2;

#[test]
fn a_signal_while_waiting_withdraws_the_request_so_the_next_run_asks_at_once() {
    let _env = env();
    let s = committed("session-request-pairing-signal");
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, _) = request_pairing(&s, &["--timeout", "20"], |_, _| {
        assert_eq!(open_once(&requests, 1).len(), 1);
        assert!(
            nxs::interrupt::ask(SIGINT),
            "the waiting run holds the signal"
        );
    });

    let err = error(&outcome);
    assert_eq!(err["kind"], "pairing_expired", "{err}");
    assert!(err["msg"].as_str().unwrap().contains("withdrew"), "{err}");
    assert!(
        open_once(&requests, 0).is_empty(),
        "the request was withdrawn at the relay"
    );
    let (again, lines) = request_pairing(&s, &["--timeout", "1"], |_, _| {
        assert_eq!(open_once(&requests, 1).len(), 1);
    });
    assert_eq!(lines[0]["state"], "waiting", "{lines:?}");
    assert_eq!(
        error(&again)["kind"],
        "pairing_expired",
        "the timeout ran out"
    );
}

#[test]
fn a_run_while_a_request_of_the_session_is_open_fails_at_once_and_prints_no_link() {
    let _env = env();
    let s = committed("session-request-pairing-open");
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (first, second) = thread::scope(|scope| {
        let (sender, lines) = mpsc::channel();
        let running = scope.spawn(|| {
            let mut out = Lines(sender, Vec::new());
            let argv = ["session", "request-pairing", "--timeout", "20"];
            run_to(&s.host, &s.base, &s.repo, Some(&s.session), &argv, &mut out)
        });
        let open = lines.recv_timeout(WAIT).expect("the link's open line");
        assert_eq!(open["state"], "open", "{open}");
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");

        let second = s.session(&["session", "request-pairing", "--timeout", "20"]);

        let open = open_once(&requests, 1);
        block_on(requests.decline(&open[0])).unwrap();
        (running.join().unwrap(), second)
    });

    let text = common::stdout(&second);
    assert!(!text.contains("\"state\":\"open\""), "no link: {text}");
    let err = error(&second);
    assert_eq!(err["kind"], "conflict", "{err}");
    assert!(err["msg"].as_str().unwrap().contains("until"), "{err}");
    assert_eq!(error(&first)["kind"], "pairing_declined");
}

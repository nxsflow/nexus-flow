//! `nxs session request-pairing [--timeout <seconds>]` (RFC 0011, "Joining the person's account
//! without a scan"): pm's session, signed in to manufakt.io, learns the person's account identity
//! from `relayApi.accountIdentity`, posts its invitation to the account's pairing mailbox at the
//! stage's relay, and prints JSON lines: `waiting` with its fingerprint as digits and words, then
//! `paired` with its certified invitation. A relay without the account's mailbox is `not_found`,
//! a backend that knows no account `not_found` too, a session not signed in `sign_in_required`,
//! and a role session or no session at all `validation`.
//!
//! The broker, the backend and the relay's gate are fakes (`common/manufaktio.rs`), in front of
//! NoCentralDB's test relay; every test of this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::io::{self, Write};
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

/// How long the relay may take before a test fails.
const WAIT: Duration = Duration::from_secs(30);

/// An account identity the test relay holds no mailbox for.
const IDENTITY: &str = "abababababababababababababababababababababababababababababababab";

/// pm's session signed in to the staging stage, whose relay is the fake's gate, with a backend
/// that knows the person's account `IDENTITY`.
fn signed_in(test: &str) -> Setup {
    let s = Setup::with_gate(test);
    s.fake.state.lock().unwrap().known = Known::Identity(IDENTITY.to_owned());
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s
}

#[test]
fn a_relay_without_the_accounts_mailbox_is_not_found_and_says_to_open_the_requests_once() {
    let _env = env();
    let s = signed_in("session-request-pairing-no-mailbox");

    let err = error(&s.session(&["session", "request-pairing", "--timeout", "30"]));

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

    let err = error(&s.session(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "not_found", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nxs sign-in"),
        "{err}"
    );
}

#[test]
fn a_session_not_signed_in_is_sign_in_required() {
    let _env = env();
    let s = Setup::with_gate("session-request-pairing-not-signed-in");

    let err = error(&s.session(&["session", "request-pairing"]));

    assert_eq!(err["kind"], "sign_in_required", "{err}");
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
/// the device with the `waiting` line; gives the outcome and every line it wrote.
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
    let s = Setup::with_account("session-request-pairing-paired");
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |waiting, _| {
        let open = open_once(&requests, 1);
        assert_eq!(open.len(), 1, "{open:?}");
        assert_eq!(open[0].kind(), PairingKind::Agent);
        assert_eq!(
            open[0].fingerprint(),
            waiting["fingerprint"].as_str().unwrap()
        );
        let [first, second] = open[0].challenge();
        let words = &waiting["fingerprint_words"];
        let typed = [
            words[first - 1].as_str().unwrap(),
            words[second - 1].as_str().unwrap(),
        ];
        block_on(requests.accept(&open[0], typed)).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    assert_eq!(lines.len(), 2, "{lines:?}");
    let waiting = &lines[0];
    assert_eq!(waiting["session"], s.session.as_str());
    assert_eq!(waiting["state"], "waiting");
    assert_eq!(waiting["fingerprint_words"].as_array().unwrap().len(), 32);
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
    assert_eq!(
        keys,
        [
            "fingerprint",
            "fingerprint_words",
            "session",
            "state",
            "until"
        ]
    );
    let paired = &lines[1];
    assert_eq!(paired["session"], s.session.as_str());
    assert_eq!(paired["state"], "paired");
    let invitation = paired["invitation"].as_str().unwrap();
    assert!(invitation.starts_with("ncdb-invite-"), "{paired}");
    drop(requests);
    let added = block_on(device.member_add(invitation, "pm", None, None, None)).unwrap();
    assert_eq!(added.member, paired["member"].as_str().unwrap());
    assert_eq!(added.kind, MemberKind::Agent);
}

#[test]
fn a_declined_request_prints_waiting_and_fails_with_pairing_declined() {
    let _env = env();
    let s = Setup::with_account("session-request-pairing-declined");
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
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
    let s = Setup::with_account("session-request-pairing-expired");
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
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

//! `nxs member requests` on a device signed in to manufakt.io (RFC 0011, "The person accepts";
//! RFC 0001, "Pairing through the relay"; NXS-516): a device that syncs through its stage's relay,
//! with no relay of its own, follows the account's pairing mailbox through that relay, with a
//! relay token from the stage's backend, exactly as `nxs sync` does. It lists a pm session's
//! request and, in a terminal, accepts it once the person types the two words.
//!
//! The broker, the backend and the relay's gate are fakes (`common/manufaktio.rs`), in front of
//! NoCentralDB's admitting test relay; the asking session reaches the relay behind the gate.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{block_on, json, options, scratch, stderr, stdout};
use manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::pairing::Asking;
use nexus_flow_facade::testing::relay::Relay;
use nxs::{Outcome, Terminal};
use terminal::{in_terminal, typing};

/// A repository with its space, on a device signed in to the fake's staging stage, whose relay
/// is the gate in front of an admitting test relay; the device sets no relay of its own.
struct SignedDevice {
    base: PathBuf,
    repo: PathBuf,
    fake: Manufaktio,
    host: Arc<FakeHost>,
    gate: Arc<Gate>,
    relay: Arc<Relay>,
    identity: String,
}

impl SignedDevice {
    fn new(test: &str) -> SignedDevice {
        let base = scratch(test);
        let repo = base.join("repo");
        let relay = Arc::new(Relay::admitting());
        let gate = Arc::new(Gate::start(&relay.url()));
        let fake = Manufaktio::with_gate(Known::Unknown, Arc::clone(&gate), Arc::clone(&relay));
        let host = FakeHost::on(&fake);
        ok(nxs(&host, &base, &repo, &["init"]));
        let signed = ok(nxs(&host, &base, &repo, &["sign-in", "--stage", "staging"]));
        assert_eq!(signed["account"], "kept", "{signed}");
        ok(nxs(&host, &base, &repo, &["sync", "--timeout", "30"]));
        let identity = ok(nxs(&host, &base, &repo, &["account", "identity"]))["account_identity"]
            .as_str()
            .unwrap()
            .to_owned();
        SignedDevice {
            base,
            repo,
            fake,
            host,
            gate,
            relay,
            identity,
        }
    }

    fn nxs(&self, args: &[&str]) -> Outcome {
        nxs(&self.host, &self.base, &self.repo, args)
    }

    /// A pm session asking the account to pair, at the relay behind the gate.
    fn agent(&self) -> Asking {
        let folder = self.base.join("pm");
        fs::create_dir_all(&folder).unwrap();
        block_on(Asking::agent(&folder, &self.relay.url(), &self.identity))
    }

    /// Runs `nxs <args>` in a terminal, where `person` answers each question `nxs` asks.
    fn in_terminal(&self, args: &[&str], person: terminal::Person<'_>) -> (Outcome, String) {
        let data = self.base.join("data");
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        in_terminal(person, |stdin, out| {
            let argv = std::iter::once("nxs").chain(args.iter().copied());
            let terminal = Terminal::new(true, Some(100), |_| None);
            nxs::run_hosted_in_with_io(
                host,
                terminal,
                argv,
                &self.repo,
                || Ok(options(&data)),
                stdin,
                out,
            )
        })
    }
}

impl Drop for SignedDevice {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs `nxs <args>` in `dir` with `host`, with the data directory `base/data`.
fn nxs(host: &Arc<FakeHost>, base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let host: Arc<dyn nxs::manufaktio::Host> = host.clone();
    nxs::run_hosted(host, argv, dir, || Ok(options(&data)))
}

fn ok(out: Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{}{}", stdout(&out), stderr(&out));
    json(&out)
}

#[test]
fn a_signed_in_device_lists_and_accepts_a_sessions_pairing_through_the_stages_relay() {
    let device = SignedDevice::new("member-requests-manufaktio");
    let settings = fs::read_to_string(device.base.join("data").join("device.toml")).unwrap();
    assert!(
        !settings.contains("relay"),
        "no relay of its own: {settings}"
    );
    // Following the requests once puts the account's mailbox record at the relay.
    assert_eq!(
        ok(device.nxs(&["member", "requests"])),
        serde_json::json!([])
    );
    let asking = device.agent();

    let listed = ok(device.nxs(&["member", "requests"]));
    let person = typing(&asking);
    let (outcome, questions) = device.in_terminal(&["member", "requests"], &person);

    let rows = listed.as_array().expect("an array");
    assert_eq!(rows.len(), 1, "{listed}");
    assert_eq!(rows[0]["kind"], "agent");
    assert_eq!(rows[0]["fingerprint"], asking.fingerprint());
    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    assert!(
        questions.contains("from the session's conversation"),
        "{questions}"
    );
    assert!(stdout(&outcome).contains("paired"), "{}", stdout(&outcome));
    asking.outcome().expect("the session completed its pairing");
    assert_eq!(
        ok(device.nxs(&["member", "requests"])),
        serde_json::json!([])
    );
    let methods = device.fake.methods();
    assert!(
        methods.contains(&"relayApi.token".to_owned()),
        "{methods:?}"
    );
    let targets = device.gate.targets();
    assert!(
        targets
            .iter()
            .all(|t| t.starts_with("/?access_token=relay")),
        "every connection carries a relay token: {targets:?}"
    );
}

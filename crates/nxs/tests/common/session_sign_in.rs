//! What the tests of a session's sign-in to manufakt.io share (RFC 0011; NXS-457): a repository
//! with pm's session started for pairing, a fake broker and backend, and runs of `nxs` as that
//! session or as the device. The commands that run as the session read `NXS_SESSION` and
//! `NXS_DATA_DIR` from the process's environment, so every test that uses [`Setup`] holds
//! [`env`] while it runs.

#![allow(dead_code)]

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, MutexGuard};

use crate::common::{json, options, scratch, stderr, stdout};
use crate::manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::relay::Relay;
use nxs::Outcome;

/// Serializes the tests of a file, which set the process's environment.
static ENV: Mutex<()> = Mutex::new(());

pub fn env() -> MutexGuard<'static, ()> {
    ENV.lock().unwrap_or_else(|e| e.into_inner())
}

/// A repository with pm's session started for pairing, and a fake manufakt.io.
pub struct Setup {
    pub base: PathBuf,
    pub repo: PathBuf,
    pub session: String,
    pub fake: Manufaktio,
    pub host: Arc<FakeHost>,
    /// The request `nxs session start --role pm --pairing` printed.
    pub pairing_request: String,
    /// The gate in front of the stages' relay, when the fake has one.
    pub gate: Option<Arc<Gate>>,
    _relay: Option<Arc<Relay>>,
}

impl Setup {
    pub fn new(test: &str) -> Setup {
        Self::on(test, Manufaktio::start(Known::Unknown), None)
    }

    /// A setup whose stages' relay is a gate in front of an admitting test relay, which lets a
    /// connection through only with a relay token the fake backend gave.
    pub fn with_gate(test: &str) -> Setup {
        let relay = Arc::new(Relay::admitting());
        let gate = Arc::new(Gate::start(&relay.url()));
        let fake = Manufaktio::with_gate(Known::Unknown, Arc::clone(&gate), Arc::clone(&relay));
        Self::on(test, fake, Some((gate, relay)))
    }

    fn on(test: &str, fake: Manufaktio, relay: Option<(Arc<Gate>, Arc<Relay>)>) -> Setup {
        let base = scratch(test);
        let repo = base.join("repo");
        assert_eq!(crate::common::nxs(&base, &repo, &["init"]).code, 0);
        let host = FakeHost::on(&fake);
        let pairing = ["session", "start", "--role", "pm", "--pairing"];
        let started = ok(&run(&host, &base, &repo, None, &pairing));
        let session = started["session"].as_str().unwrap().to_owned();
        let pairing_request = started["pairing_request"].as_str().unwrap().to_owned();
        let (gate, relay) = relay.unzip();
        Setup {
            base,
            repo,
            session,
            fake,
            host,
            pairing_request,
            gate,
            _relay: relay,
        }
    }

    /// Runs `nxs <args>` as the session.
    pub fn session(&self, args: &[&str]) -> Outcome {
        run(
            &self.host,
            &self.base,
            &self.repo,
            Some(&self.session),
            args,
        )
    }

    /// Runs `nxs <args>` as the device.
    pub fn device(&self, args: &[&str]) -> Outcome {
        run(&self.host, &self.base, &self.repo, None, args)
    }

    pub fn folder(&self) -> PathBuf {
        self.base.join("data/sessions").join(&self.session)
    }

    pub fn sign_in_keys(&self) -> PathBuf {
        self.folder().join("sign-in.keys")
    }

    pub fn member_toml(&self) -> String {
        fs::read_to_string(self.folder().join("member.toml")).unwrap_or_default()
    }
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs `nxs <args>` in `dir` with `host` and the data directory `base/data`, as `session` when
/// one is given.
pub fn run(
    host: &Arc<FakeHost>,
    base: &Path,
    dir: &Path,
    session: Option<&str>,
    args: &[&str],
) -> Outcome {
    let data = base.join("data");
    std::env::set_var("NXS_DATA_DIR", &data);
    match session {
        Some(session) => std::env::set_var("NXS_SESSION", session),
        None => std::env::remove_var("NXS_SESSION"),
    }
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let host: Arc<dyn nxs::manufaktio::Host> = host.clone();
    let out = nxs::run_hosted(host, argv, dir, || Ok(options(&data)));
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    out
}

pub fn ok(out: &Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{} {}", stdout(out), stderr(out));
    json(out)
}

pub fn error(out: &Outcome) -> serde_json::Value {
    assert_eq!(out.code, 1, "{} {}", stdout(out), stderr(out));
    json(out)["error"].clone()
}

/// `seconds` since the Unix epoch in RFC 3339 UTC, to the second.
pub fn rfc3339(seconds: u64) -> String {
    chrono::DateTime::from_timestamp(seconds as i64, 0)
        .unwrap()
        .format("%Y-%m-%dT%H:%M:%SZ")
        .to_string()
}

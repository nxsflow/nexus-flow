//! Every command runs as the session `NXS_SESSION` names (RFC 0001, "Reading and writing": the
//! member a command runs as; NXS-313, finding F9): on a session's machine with no key store, such
//! as a cloud container, a paired pm session reads the space with `nxs member`, `nxs ticket`
//! (`nxs ticket history` too, NXS-370), `nxs decision`, `nxs prime` and `nxs request`, and never
//! sees the `no_key_store` refusal.
//!
//! The session's commands run the `nxs` binary in a process of its own, with `NXS_SESSION`
//! and `NXS_DATA_DIR` set and D-Bus pointed at nothing, so the Secret Service is unreachable, as
//! in `errors.rs`. Linux only, for that reason. This process's environment is never changed, so
//! the tests run side by side.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::relay::Relay;
use serde_json::Value;

/// A repository whose device wrote a ticket, a decision and a request, and a pm session paired
/// into the device's account and synced through the device's relay, on a machine of its own.
struct Paired {
    base: PathBuf,
    session: String,
    /// The test relay; it serves until the test ends.
    _relay: Relay,
}

/// The output of a run of the binary.
struct Run {
    code: Option<i32>,
    stdout: String,
    stderr: String,
}

impl Paired {
    fn new(test: &str) -> Paired {
        let base = scratch(test);
        let repo = base.join("repo");
        let device = |args: &[&str]| {
            let out = nxs(&base, &repo, args);
            assert_eq!(out.code, 0, "device nxs {args:?}: {}", stdout(&out));
            json(&out)
        };
        device(&["init"]);
        fs::create_dir_all(repo.join("factory/roles")).unwrap();
        fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        let setup = options(&base.join("data"));
        let relay = block_on(Relay::allowing(&setup.data, setup.keys));
        let url = relay.url();
        sync(&base, &["sync", "--relay", &url, "--timeout", "30"]);
        device(&["space", "create-coordination", "--name", "app"]);
        device(&["request", "create", "--to", "app", "--title", "Webhook"]);
        device(&[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            "For pm",
            "--description",
            "Written on the device",
        ]);
        device(&[
            "decision",
            "add",
            "--title",
            "Sessions read the space",
            "--why",
            "Because it holds",
            "--instead-of",
            "The option not taken",
            "--decided-by",
            "Carsten",
            "--topic",
            "sessions",
        ]);

        let mut paired = Paired {
            base: base.clone(),
            session: String::new(),
            _relay: relay,
        };
        let started = paired.ok(&["session", "start", "--role", "pm", "--pairing"]);
        paired.session = started["session"].as_str().unwrap().to_owned();
        let request = started["pairing_request"].as_str().unwrap();
        let response = device(&["member", "pair", request])["response"]
            .as_str()
            .unwrap()
            .to_owned();
        let completed = paired.ok(&["session", "complete-pairing", &response]);
        let invitation = completed["invitation"].as_str().unwrap();
        device(&["member", "add", invitation, "--role", "pm"]);
        sync(&base, &["sync", "--timeout", "30"]);
        paired.ok(&["sync", "--relay", &url, "--timeout", "30"]);
        paired
    }

    /// Runs `nxs <args>` in the repository on the session's machine: no key store, the data
    /// directory `pm-data`, and `NXS_SESSION` naming the session once it has one.
    fn run(&self, args: &[&str]) -> Run {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nxs"));
        command
            .args(args)
            .current_dir(self.base.join("repo"))
            .env("NXS_DATA_DIR", self.base.join("pm-data"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                "unix:path=/nonexistent/nxs-test-bus",
            )
            .env_remove("NXS_SESSION");
        if !self.session.is_empty() {
            command.env("NXS_SESSION", &self.session);
        }
        let out = command.output().expect("run nxs");
        Run {
            code: out.status.code(),
            stdout: String::from_utf8_lossy(&out.stdout).into_owned(),
            stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
        }
    }

    /// [`Paired::run`], which must succeed without a word about a key store; returns its stdout,
    /// JSON unless `--md` is among `args`.
    fn read(&self, args: &[&str]) -> String {
        let run = self.run(args);
        let both = format!("{}{}", run.stdout, run.stderr);
        assert_eq!(run.code, Some(0), "nxs {args:?} as the session: {both}");
        assert!(!both.contains("no_key_store"), "{both}");
        assert!(!both.contains("key store"), "{both}");
        run.stdout
    }

    /// [`Paired::read`] as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let text = self.read(args);
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("JSON ({e}): {text}"))
    }
}

impl Drop for Paired {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// Runs the device's `nxs <args>`, a sync, which must succeed.
#[track_caller]
fn sync(base: &std::path::Path, args: &[&str]) -> Value {
    ok(nxs(base, &base.join("repo"), args))
}

#[track_caller]
fn ok(out: nxs::Outcome) -> Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

#[test]
fn nxs_member_list_runs_as_the_session_without_a_key_store() {
    let paired = Paired::new("session-cmd-member");

    let members = paired.ok(&["member", "list"]);

    let roles: Vec<&str> = members
        .as_array()
        .unwrap_or_else(|| panic!("a list: {members}"))
        .iter()
        .filter_map(|m| m["role"].as_str())
        .collect();
    assert!(roles.contains(&"pm"), "{members}");
}

#[test]
fn nxs_ticket_list_runs_as_the_session_without_a_key_store() {
    let paired = Paired::new("session-cmd-ticket");

    let json = paired.ok(&["ticket", "list"]).to_string();
    let md = paired.read(&["ticket", "list", "--md"]);

    assert!(json.contains("For pm"), "{json}");
    assert!(md.contains("For pm"), "{md}");
}

#[test]
fn nxs_ticket_history_runs_as_the_session_without_a_key_store() {
    let paired = Paired::new("session-cmd-history");
    let list = paired.ok(&["ticket", "list"]);
    let key = list[0]["key"]
        .as_str()
        .unwrap_or_else(|| panic!("a ticket: {list}"));

    let history = paired.ok(&["ticket", "history", key]);
    let md = paired.read(&["ticket", "history", key, "--md"]);

    assert_eq!(history["key"], key, "{history}");
    assert_eq!(history["waits_for"], "R6", "{history}");
    assert!(md.starts_with(&format!("# {key} history\n")), "{md}");
}

#[test]
fn nxs_decision_list_runs_as_the_session_without_a_key_store() {
    let paired = Paired::new("session-cmd-decision");

    let json = paired.ok(&["decision", "list"]).to_string();
    let md = paired.read(&["decision", "list", "--md"]);

    assert!(json.contains("Sessions read the space"), "{json}");
    assert!(md.contains("Sessions read the space"), "{md}");
}

#[test]
fn nxs_prime_runs_as_the_session_without_a_key_store() {
    let paired = Paired::new("session-cmd-prime");

    let json = paired.ok(&["prime"]).to_string();
    let md = paired.read(&["prime", "--md"]);

    assert!(json.contains("Sessions read the space"), "{json}");
    assert!(md.contains("Sessions read the space"), "{md}");
}

#[test]
fn nxs_request_list_runs_as_the_session_without_a_key_store() {
    let paired = Paired::new("session-cmd-request");

    let requests = paired.ok(&["request", "list"]).to_string();

    assert!(requests.contains("Webhook"), "{requests}");
}

/// NXS-668: a command that writes waits while another process holds the session database's lock,
/// says so once on stderr, and writes once it is free; a command that reads does not wait.
#[test]
fn a_command_that_writes_waits_for_another_process_that_holds_the_lock() {
    let paired = Paired::new("session-cmd-lock");
    let lock = paired
        .base
        .join("pm-data/sessions")
        .join(&paired.session)
        .join("db.lock");
    let held = fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(&lock)
        .unwrap();
    held.lock().unwrap();

    let read = paired.run(&["ticket", "list"]);
    assert_eq!(read.code, Some(0), "{}{}", read.stdout, read.stderr);
    assert!(!read.stderr.contains("waiting"), "{}", read.stderr);

    let release = std::thread::spawn(move || {
        std::thread::sleep(std::time::Duration::from_secs(3));
        held.unlock().unwrap();
    });
    let started = std::time::Instant::now();
    let write = paired.run(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Written once the lock was free",
        "--description",
        "Waited for another process",
    ]);
    release.join().unwrap();
    assert_eq!(write.code, Some(0), "{}{}", write.stdout, write.stderr);
    assert!(
        write
            .stderr
            .contains("nxs: waiting for another nxs command that writes"),
        "{}",
        write.stderr
    );
    assert!(started.elapsed() >= std::time::Duration::from_secs(2));
}

/// NXS-668: every command on the list of commands that open for reading runs without a write,
/// so none meets the refusal of a write on a database opened for reading.
#[test]
fn the_commands_that_open_for_reading_write_nothing() {
    let paired = Paired::new("session-cmd-reading");
    let listed = paired.ok(&["ticket", "list"]);
    let key = listed.to_string();
    let key = key
        .split("\"key\":\"")
        .nth(1)
        .and_then(|rest| rest.split('"').next())
        .expect("a ticket key")
        .to_owned();
    let k = key.as_str();
    let commands: &[&[&str]] = &[
        &["ticket", "list"],
        &["ticket", "show", k],
        &["ticket", "branch", k],
        &["ticket", "history", k],
        &["ticket", "mentioned-by", k],
        &["ticket", "next"],
        &["ticket", "ready"],
        &["ticket", "blocked"],
        &["ticket", "deferred"],
        &["ticket", "closed"],
        &["ticket", "archived"],
        &["ticket", "recap"],
        &["ticket", "search", "pm"],
        &["goal", "list"],
        &["decision", "list"],
        &["status", "draft"],
        &["status", "list"],
        &["status", "waiting"],
        &["member", "list"],
        &["repository", "list"],
        &["factory", "list"],
        &["factory", "proposals"],
        &["request", "list"],
        &["needs-owner", "list"],
        &["prime"],
        &["sync", "--status"],
    ];
    for args in commands {
        let run = paired.run(args);
        let both = format!("{}{}", run.stdout, run.stderr);
        assert!(!both.contains("opened for reading"), "nxs {args:?}: {both}");
        assert!(
            !both.contains("waiting for another"),
            "nxs {args:?}: {both}"
        );
        assert_ne!(run.code, Some(101), "nxs {args:?} panicked: {both}");
        eprintln!("nxs {args:?}: {:?}", run.code);
    }
}

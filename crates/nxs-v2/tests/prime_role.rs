//! `nxs prime`'s role block (RFC 0003, "`nxs prime`"): run as a session, `nxs prime` prints the
//! session's `role`, `role_file`, `ticket` and `ticket_key` from its role record, as keys
//! before `decisions` in JSON, and under "# Role" before "# Decisions in force" in Markdown. The
//! Markdown's `ticket` line shows the key, or the record's ref when the local copy does not hold
//! the ticket, and is left out when the record names no ticket. `decisions` is unchanged. Run as
//! the device, it prints no role block.
//!
//! The role file's `prime` block (NXS-344): with `topics`, `decision_topics` follows the role
//! block, sorted and without repeats and then `all`, and `decisions` holds only the decisions in
//! force with one of them or with `all`; Markdown says so in a line under "# Decisions in force".
//! An invalid block or a missing role file prints every decision in force and adds
//! `role_file_error` after `ticket_key`, and in Markdown as the Role block's last line, with exit
//! 0.
//!
//! The device adds pm, pm adds its coder sessions with their tickets, and each syncs through the
//! in-process test relay. The sessions' commands run the `nxs-v2` binary in a process of its own,
//! with `NXS_SESSION` and `NXS_DATA_DIR` set, as in `session_commands.rs`; this process's
//! environment is never changed. Linux only, for that reason.

#![cfg(target_os = "linux")]

mod common;

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::relay::Relay;
use serde_json::Value;

/// A repository with a ticket and a decision the device wrote, pm paired and added by the
/// device, synced through a test relay.
struct Space {
    base: PathBuf,
    url: String,
    space: String,
    ticket_id: String,
    ticket_key: String,
    pm: String,
    _relay: Relay,
}

impl Space {
    fn new(test: &str) -> Space {
        let base = scratch(test);
        let repo = base.join("repo");
        let device = |args: &[&str]| {
            let out = nxs(&base, &repo, args);
            assert_eq!(out.code, 0, "device nxs {args:?}: {}", stdout(&out));
            json(&out)
        };
        let init = device(&["init"]);
        fs::create_dir_all(repo.join("factory/roles")).unwrap();
        fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        fs::write(repo.join("factory/roles/coder.md"), "# Role: coder\n").unwrap();
        let setup = options(&base.join("data"));
        let relay = block_on(Relay::allowing(&setup.data, setup.keys));
        let url = relay.url();
        device(&["sync", "--relay", &url, "--timeout", "30"]);
        let ticket = device(&[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            "The coder's ticket",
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

        let mut space = Space {
            space: init["space"].as_str().unwrap().to_owned(),
            ticket_id: ticket["id"].as_str().unwrap().to_owned(),
            ticket_key: ticket["key"].as_str().unwrap().to_owned(),
            base: base.clone(),
            url: url.clone(),
            pm: String::new(),
            _relay: relay,
        };
        let started = space.ok(None, &["session", "start", "--role", "pm", "--pairing"]);
        space.pm = started["session"].as_str().unwrap().to_owned();
        let request = started["pairing_request"].as_str().unwrap();
        let response = device(&["member", "pair", request])["response"]
            .as_str()
            .unwrap()
            .to_owned();
        let completed = space.ok(Some(&space.pm), &["session", "complete-pairing", &response]);
        let invitation = completed["invitation"].as_str().unwrap();
        device(&["member", "add", invitation, "--role", "pm"]);
        device(&["sync", "--timeout", "30"]);
        space.ok(
            Some(&space.pm),
            &["sync", "--relay", &url, "--timeout", "30"],
        );
        space
    }

    /// Starts a coder session, which pm adds with `ticket`, and syncs both; returns the session.
    fn coder(&self, ticket: Option<&str>) -> String {
        self.role_session("coder", ticket)
    }

    /// Starts a session, which pm adds with `role` and `ticket`, and syncs both; returns the
    /// session.
    fn role_session(&self, role: &str, ticket: Option<&str>) -> String {
        let started = self.ok(None, &["session", "start"]);
        let session = started["session"].as_str().unwrap().to_owned();
        let invitation = started["invitation"].as_str().unwrap();
        let mut add = vec!["member", "add", invitation, "--role", role];
        if let Some(ticket) = ticket {
            add.extend(["--ticket", ticket]);
        }
        self.ok(Some(&self.pm), &add);
        self.ok(Some(&self.pm), &["sync", "--timeout", "30"]);
        self.ok(
            Some(&session),
            &["sync", "--relay", &self.url, "--timeout", "30"],
        );
        session
    }

    /// The ticket's ref, `<space id>/<object id>`.
    fn ticket(&self) -> String {
        format!("{}/{}", self.space, self.ticket_id)
    }

    /// Runs `nxs-v2 <args>` in the repository on pm's machine, with no key store, the data
    /// directory `pm-data`, and `NXS_SESSION` naming `session` when it is given; it must succeed.
    /// Returns its stdout.
    fn read(&self, session: Option<&str>, args: &[&str]) -> String {
        let mut command = Command::new(env!("CARGO_BIN_EXE_nxs-v2"));
        command
            .args(args)
            .current_dir(self.base.join("repo"))
            .env("NXS_DATA_DIR", self.base.join("pm-data"))
            .env(
                "DBUS_SESSION_BUS_ADDRESS",
                "unix:path=/nonexistent/nxs-v2-test-bus",
            )
            .env_remove("NXS_SESSION");
        if let Some(session) = session {
            command.env("NXS_SESSION", session);
        }
        let out = command.output().expect("run nxs-v2");
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "nxs {args:?} as {session:?}: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    /// [`Space::read`] as JSON.
    fn ok(&self, session: Option<&str>, args: &[&str]) -> Value {
        let text = self.read(session, args);
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("JSON ({e}): {text}"))
    }

    /// Writes the role file `factory/roles/<role>.md` in the working tree.
    fn role_file(&self, role: &str, text: &str) {
        let path = self
            .base
            .join("repo/factory/roles")
            .join(format!("{role}.md"));
        fs::write(path, text).unwrap();
    }

    /// The device adds a decision with `topic`, and the device and pm sync.
    fn decision(&self, title: &str, topic: &str) {
        let repo = self.base.join("repo");
        for args in [
            &[
                "decision",
                "add",
                "--title",
                title,
                "--why",
                "Because it holds",
                "--instead-of",
                "The option not taken",
                "--decided-by",
                "Carsten",
                "--topic",
                topic,
            ][..],
            &["sync", "--timeout", "30"],
        ] {
            let out = nxs(&self.base, &repo, args);
            assert_eq!(out.code, 0, "device nxs {args:?}: {}", stdout(&out));
        }
        self.ok(Some(&self.pm), &["sync", "--timeout", "30"]);
    }

    /// The device's `nxs prime`, in JSON.
    fn device_prime(&self) -> String {
        stdout(&nxs(&self.base, &self.base.join("repo"), &["prime"]))
    }
}

impl Drop for Space {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A Markdown prime from its first heading after "Using nxs".
fn without_usage(md: &str) -> &str {
    assert!(md.starts_with("# Using nxs\n"), "{md}");
    let at = md[1..].find("\n# ").expect("a part after the usage") + 2;
    &md[at..]
}

/// The usage part of `nxs prime`'s JSON with the brace before it: `{"usage":[…],`.
fn usage_part(text: &str) -> &str {
    assert!(text.starts_with("{\"usage\":["), "{text}");
    let end = text.find("],\"").expect("a key after usage") + 2;
    &text[..end]
}

/// The text after `"decisions":` in a line of JSON: what follows the role block's keys.
fn decisions_part(text: &str) -> &str {
    let at = text.find("\"decisions\":").expect("a decisions key");
    &text[at..]
}

#[test]
fn a_coder_session_prints_its_role_block_before_the_decisions() {
    let space = Space::new("prime-role-coder");
    let coder = space.coder(Some(&space.ticket()));

    let text = space.read(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    let device = space.device_prime();
    let expected = format!(
        "{}\"role\":\"coder\",\"role_file\":\"factory/roles/coder.md\",\"ticket\":\"{}\",\"ticket_key\":\"{}\",",
        usage_part(&device),
        space.ticket(),
        space.ticket_key
    );
    assert!(
        text.starts_with(&expected),
        "the usage first, as a device prints it, then the role block: {text}"
    );
    assert_eq!(
        decisions_part(&text),
        decisions_part(&device),
        "decisions is byte for byte what it is without the role block"
    );
    assert!(
        !device.contains("\"role\""),
        "the device prints no role block: {device}"
    );
    let device_md = stdout(&nxs(
        &space.base,
        &space.base.join("repo"),
        &["--md", "prime"],
    ));
    let (usage_md, decisions_md) = device_md.split_at(
        device_md
            .find("# Decisions in force\n")
            .expect("a decisions part"),
    );
    assert!(usage_md.starts_with("# Using nxs\n"), "{device_md}");
    assert_eq!(
        md,
        format!(
            "{usage_md}# Role\n\n- role: coder\n- role_file: factory/roles/coder.md\n- ticket: {}\n\n{decisions_md}",
            space.ticket_key
        )
    );
}

#[test]
fn the_ticket_line_falls_back_to_the_ref_and_is_left_out_without_a_ticket() {
    let space = Space::new("prime-role-fallback");
    // A ticket the local copy does not hold: an object id no ticket has.
    let missing = format!("{}/00112233445566778899aabbccddeeff", space.space);
    let coder = space.coder(Some(&missing));

    let missing_json = space.ok(Some(&coder), &["prime"]);
    let missing_md = space.read(Some(&coder), &["prime", "--md"]);
    let pm_json = space.ok(Some(&space.pm), &["prime"]);
    let pm_md = space.read(Some(&space.pm), &["prime", "--md"]);

    assert_eq!(missing_json["ticket"], missing.as_str());
    assert_eq!(missing_json["ticket_key"], Value::Null);
    assert!(
        without_usage(&missing_md).starts_with(&format!(
            "# Role\n\n- role: coder\n- role_file: factory/roles/coder.md\n- ticket: {missing}\n\n# Decisions in force\n"
        )),
        "{missing_md}"
    );
    assert_eq!(pm_json["role"], "pm");
    assert_eq!(pm_json["role_file"], "factory/roles/pm.md");
    assert_eq!(
        pm_json.get("ticket"),
        Some(&Value::Null),
        "present and null: {pm_json}"
    );
    assert_eq!(
        pm_json.get("ticket_key"),
        Some(&Value::Null),
        "present and null: {pm_json}"
    );
    assert!(
        without_usage(&pm_md).starts_with(
            "# Role\n\n- role: pm\n- role_file: factory/roles/pm.md\n\n# Decisions in force\n"
        ),
        "{pm_md}"
    );
}

/// The titles of `decisions` in a prime's JSON.
fn titles(prime: &Value) -> Vec<&str> {
    prime["decisions"]
        .as_array()
        .expect("a decisions list")
        .iter()
        .map(|d| d["title"].as_str().unwrap())
        .collect()
}

#[test]
fn a_prime_block_with_topics_prints_decision_topics_and_only_their_decisions_and_all() {
    let space = Space::new("prime-role-topics");
    space.decision("A review rule", "review");
    space.decision("A rule for everyone", "all");
    space.decision("An unrelated rule", "other");
    space.role_file(
        "pm",
        "---\nname: pm\nprime:\n  topics: [sessions, review, sessions, all]\n---\n\n# Role: pm\n",
    );

    let text = space.read(Some(&space.pm), &["prime"]);
    let json: Value = serde_json::from_str(&text).unwrap();
    let md = space.read(Some(&space.pm), &["prime", "--md"]);
    let device: Value = serde_json::from_str(&space.device_prime()).unwrap();

    assert!(
        text.contains(
            "\"ticket_key\":null,\"decision_topics\":[\"review\",\"sessions\",\"all\"],\"decisions\":["
        ),
        "decision_topics sorted, unique, then all, between the role block and decisions: {text}"
    );
    assert!(json.get("role_file_error").is_none(), "{json}");
    let expected: Vec<&str> = titles(&device)
        .into_iter()
        .filter(|t| *t != "An unrelated rule")
        .collect();
    assert_eq!(expected.len(), 3, "{device}");
    assert_eq!(
        titles(&json),
        expected,
        "in the order of every decision in force"
    );
    assert!(
        without_usage(&md).contains(
            "# Decisions in force\n\nOnly the topics review, sessions and all; `nxs decision list --current` prints every decision in force.\n\n"
        ),
        "{md}"
    );
    assert!(!md.contains("An unrelated rule"), "{md}");
    assert!(
        device.get("decision_topics").is_none(),
        "the device reads no role file: {device}"
    );
}

#[test]
fn an_invalid_block_or_a_missing_role_file_prints_role_file_error_and_every_decision() {
    let space = Space::new("prime-role-file-error");
    space.decision("A review rule", "review");
    space.role_file("legal", "# Role: legal\n");
    let legal = space.role_session("legal", None);
    fs::remove_file(space.base.join("repo/factory/roles/legal.md")).unwrap();
    let coder = space.coder(None);
    space.role_file(
        "coder",
        "---\nprime:\n  topic: [review]\n---\n\n# Role: coder\n",
    );
    space.role_file("pm", "---\nprime: [tickets\n---\n# Role: pm\n");

    let device = space.device_prime();
    let coder_text = space.read(Some(&coder), &["prime"]);
    let coder_md = space.read(Some(&coder), &["prime", "--md"]);
    let legal_json = space.ok(Some(&legal), &["prime"]);
    let pm_json = space.ok(Some(&space.pm), &["prime"]);

    let coder_json: Value = serde_json::from_str(&coder_text).unwrap();
    let error = &coder_json["role_file_error"];
    assert_eq!(error["code"], "invalid_prime_block", "{coder_json}");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("factory/roles/coder.md") && message.contains("prime.topic"),
        "names the file and the key: {message}"
    );
    assert!(
        coder_text.contains(&format!(
            "\"ticket_key\":null,\"role_file_error\":{{\"code\":\"invalid_prime_block\",\"message\":{}}},\"decisions\":",
            serde_json::to_string(message).unwrap()
        )),
        "role_file_error follows ticket_key, and no decision_topics: {coder_text}"
    );
    assert_eq!(
        decisions_part(&coder_text),
        decisions_part(&device),
        "every decision in force"
    );
    assert!(
        without_usage(&coder_md).starts_with(&format!(
            "# Role\n\n- role: coder\n- role_file: factory/roles/coder.md\n- role_file_error: {message}\n\n# Decisions in force\n\n2026-"
        )),
        "{coder_md}"
    );
    assert_eq!(legal_json["role_file_error"]["code"], "role_file_missing");
    assert!(
        legal_json["role_file_error"]["message"]
            .as_str()
            .unwrap()
            .contains("factory/roles/legal.md"),
        "{legal_json}"
    );
    assert_eq!(pm_json["role_file_error"]["code"], "invalid_prime_block");
    assert_eq!(titles(&pm_json).len(), 2, "{pm_json}");
    assert!(
        !device.contains("role_file_error"),
        "the device reads no role file: {device}"
    );
}

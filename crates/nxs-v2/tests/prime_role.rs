//! `nxs prime`'s role block (RFC 0003, "`nxs prime`"): run as a session, `nxs prime` prints the
//! session's `role`, `role_file`, `ticket` and `ticket_key` from its role record, as keys
//! before `decisions` in JSON, and under "# Role" before "# Decisions in force" in Markdown. The
//! Markdown's `ticket` line shows the key, or the record's ref when the local copy does not hold
//! the ticket, and is left out when the record names no ticket. `decisions` is unchanged. Run as
//! the device, it prints no role block.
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
        let started = self.ok(None, &["session", "start"]);
        let session = started["session"].as_str().unwrap().to_owned();
        let invitation = started["invitation"].as_str().unwrap();
        let mut add = vec!["member", "add", invitation, "--role", "coder"];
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

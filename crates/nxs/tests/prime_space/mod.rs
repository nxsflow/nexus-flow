//! The fixture the `nxs prime` tests of a session share (`prime_role.rs`, `prime_tickets.rs`):
//! a repository with a ticket and a decision the device wrote, pm paired and added by the device,
//! and sessions pm adds, each synced through the in-process test relay. A session's commands run
//! the `nxs` binary in a process of its own, with `NXS_SESSION` and `NXS_DATA_DIR` set; this
//! process's environment is never changed.

#![allow(dead_code)]

use std::fs;
use std::path::PathBuf;
use std::process::Command;

use crate::common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::relay::Relay;
use serde_json::Value;

/// A repository with a ticket and a decision the device wrote, pm paired and added by the
/// device, synced through a test relay.
pub struct Space {
    pub base: PathBuf,
    pub url: String,
    pub space: String,
    pub ticket_id: String,
    pub ticket_key: String,
    pub pm: String,
    _relay: Relay,
}

impl Space {
    /// A repository whose factory space holds no text, as a space created before the factory
    /// spaces gets at its first sync: `nxs init`'s shipped defaults are not installed, so every
    /// member reads the files, and the working tree holds only the role files written here.
    pub fn new(test: &str) -> Space {
        Space::created(test, false)
    }

    /// [`Space::new`] through `nxs init`, which installs the shipped defaults into the factory
    /// space and writes the factory's files.
    pub fn initialised(test: &str) -> Space {
        Space::created(test, true)
    }

    fn created(test: &str, defaults: bool) -> Space {
        let base = scratch(test);
        let repo = base.join("repo");
        let device = |args: &[&str]| {
            let out = nxs(&base, &repo, args);
            assert_eq!(out.code, 0, "device nxs {args:?}: {}", stdout(&out));
            json(&out)
        };
        let space_id = if defaults {
            device(&["init"])["space"].as_str().unwrap().to_owned()
        } else {
            let setup = options(&base.join("data"));
            block_on(nexus_flow_facade::testing::factory::init_without_defaults(
                &repo,
                &setup.data,
                setup.keys,
            ));
            let config = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
            let line = config
                .lines()
                .find(|l| l.starts_with("repository = "))
                .expect("the repository space in nexus-flow.toml");
            line.trim_start_matches("repository = ")
                .trim_matches('"')
                .to_owned()
        };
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
            space: space_id,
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
    pub fn coder(&self, ticket: Option<&str>) -> String {
        self.role_session("coder", ticket)
    }

    /// Starts a session, which pm adds with `role` and `ticket`, and syncs both; returns the
    /// session.
    pub fn role_session(&self, role: &str, ticket: Option<&str>) -> String {
        self.role_member(role, ticket).0
    }

    /// [`Space::role_session`], with the session's member id as `nxs member add` printed it.
    pub fn role_member(&self, role: &str, ticket: Option<&str>) -> (String, String) {
        let started = self.ok(None, &["session", "start"]);
        let session = started["session"].as_str().unwrap().to_owned();
        let invitation = started["invitation"].as_str().unwrap();
        let mut add = vec!["member", "add", invitation, "--role", role];
        if let Some(ticket) = ticket {
            add.extend(["--ticket", ticket]);
        }
        let added = self.ok(Some(&self.pm), &add);
        self.ok(Some(&self.pm), &["sync", "--timeout", "30"]);
        self.ok(
            Some(&session),
            &["sync", "--relay", &self.url, "--timeout", "30"],
        );
        let member = added["member"].as_str().unwrap().to_owned();
        (session, member)
    }

    /// The data directory the sessions' databases live in.
    pub fn pm_data(&self) -> nexus_flow_facade::DataDir {
        options(&self.base.join("pm-data")).data
    }

    /// The ticket's ref, `<space id>/<object id>`.
    pub fn ticket(&self) -> String {
        format!("{}/{}", self.space, self.ticket_id)
    }

    /// Runs `nxs <args>` in the repository on pm's machine, with no key store, the data
    /// directory `pm-data`, and `NXS_SESSION` naming `session` when it is given; it must succeed.
    /// Returns its stdout.
    pub fn read(&self, session: Option<&str>, args: &[&str]) -> String {
        let out = self.output(session, args);
        let text = String::from_utf8_lossy(&out.stdout).into_owned();
        assert!(
            out.status.success(),
            "nxs {args:?} as {session:?}: {text}{}",
            String::from_utf8_lossy(&out.stderr)
        );
        text
    }

    /// Runs `nxs <args>` as [`Space::read`] does, and returns what it printed and its exit
    /// status, whether it succeeded or not.
    pub fn output(&self, session: Option<&str>, args: &[&str]) -> std::process::Output {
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
        if let Some(session) = session {
            command.env("NXS_SESSION", session);
        }
        command.output().expect("run nxs")
    }

    /// [`Space::read`] as JSON.
    pub fn ok(&self, session: Option<&str>, args: &[&str]) -> Value {
        let text = self.read(session, args);
        serde_json::from_str(&text).unwrap_or_else(|e| panic!("JSON ({e}): {text}"))
    }

    /// Writes the role file `factory/roles/<role>.md` in the working tree.
    pub fn role_file(&self, role: &str, text: &str) {
        let path = self
            .base
            .join("repo/factory/roles")
            .join(format!("{role}.md"));
        fs::write(path, text).unwrap();
    }

    /// The device adds a decision with `topic`, and the device and pm sync.
    pub fn decision(&self, title: &str, topic: &str) {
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
    pub fn device_prime(&self) -> String {
        stdout(&nxs(&self.base, &self.base.join("repo"), &["prime"]))
    }
}

impl Drop for Space {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A Markdown prime without its FACTORY, CONFIG, GENESIS and goals parts: for the tests of the
/// other parts. Each text part here is one line, since the working tree holds none of the files.
pub fn without_texts(md: &str) -> String {
    let mut kept = String::new();
    let mut skipping = false;
    for line in md.split_inclusive('\n') {
        if let Some(heading) = line.strip_prefix("# ") {
            skipping = ["Factory\n", "Config\n", "Genesis\n", "Goals\n"].contains(&heading);
        }
        if !skipping {
            kept.push_str(line);
        }
    }
    kept
}

/// A Markdown prime from its first heading after "Using nxs".
pub fn without_usage(md: &str) -> &str {
    assert!(md.starts_with("# Using nxs\n"), "{md}");
    let at = md[1..].find("\n# ").expect("a part after the usage") + 2;
    &md[at..]
}

/// The usage part of `nxs prime`'s JSON with the brace before it: `{"usage":[…],`.
pub fn usage_part(text: &str) -> &str {
    assert!(text.starts_with("{\"usage\":["), "{text}");
    let end = text.find("],\"").expect("a key after usage") + 2;
    &text[..end]
}

/// The decisions in a line of JSON: from `"decisions":` to the `budget` after them, whose `used`
/// differs with what else the prime holds.
pub fn decisions_part(text: &str) -> &str {
    let at = text.find("\"decisions\":").expect("a decisions key");
    let end = text.find(",\"budget\":").expect("a budget key");
    &text[at..end]
}

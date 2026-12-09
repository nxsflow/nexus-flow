//! `nxs ticket history <key>` (RFC 0002, "Commands, JSON and the seam"; RFC 0008, "The migration
//! records"), through `Engine::ticket_history`: a moved ticket's v1 part is every op record of
//! the ticket, oldest first, with its v1 author, time and change; a ticket made in v2 says that
//! its history waits for R6, with `v1` `null` rather than an empty list. `--md` says the same in
//! lines. In a terminal (NXS-367), a line per change with its local time to the minute, its author
//! and a human name for the change.

mod common;

use std::ffi::OsString;
use std::fs;
use std::path::PathBuf;

use chrono::{DateTime, Local};
use common::{block_on, json, nxs, nxs_on, options, scratch, stderr, stdout};
use nexus_flow_facade::testing::moved_ticket;
use nxs::Terminal;
use serde_json::json;

/// A terminal 80 columns wide, with colour off.
fn terminal() -> Terminal {
    Terminal::new(true, Some(80), |name| {
        (name == "NO_COLOR").then(|| OsString::from("1"))
    })
}

/// The instant `at` in this machine's local zone, to the minute, as the screen tells it.
fn local(at: &str) -> String {
    DateTime::parse_from_rfc3339(at)
        .expect("an RFC 3339 instant")
        .with_timezone(&Local)
        .format("%Y-%m-%d %H:%M")
        .to_string()
}

struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let out = nxs(&base, &base.join("repo"), &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        Repo { base }
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    /// `nxs <args>` in [`terminal`], which must succeed: its stdout.
    fn screen(&self, args: &[&str]) -> String {
        let out = nxs_on(terminal(), &self.base, &self.base.join("repo"), args);
        assert_eq!(out.code, 0, "{args:?}: {}", stderr(&out));
        stdout(&out)
    }

    /// Moves the v1 item `ab.1` in, as a run of the move writes it, and returns its key.
    fn moved(&self) -> String {
        let setup = options(&self.base.join("data"));
        block_on(moved_ticket(
            &self.base.join("repo"),
            &setup.data,
            setup.keys,
        ))
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn change(
    position: i64,
    origin: &str,
    kind: &str,
    author: &str,
    outcome: &str,
    value: Option<&str>,
) -> serde_json::Value {
    json!({
        "position": position,
        "origin": origin,
        "kind": kind,
        "author": author,
        "wall_clock": format!("2025-03-0{}T05:06:07Z", position + 1),
        "lamport": position + 1,
        "site": "1",
        "outcome": outcome,
        "value": value,
    })
}

#[test]
fn history_lists_a_moved_tickets_v1_ops_oldest_first() {
    let repo = Repo::new("ticket-history-moved");
    let key = repo.moved();
    let id = json(&repo.nxs(&["ticket", "show", &key]))["id"].clone();

    let out = repo.nxs(&["ticket", "history", &key]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out),
        json!({
            "key": key,
            "id": id,
            "v1_id": "ab.1",
            "v1": [
                change(0, "op-a", "task/item/create/", "ana", "applied", None),
                change(2, "op-c", "task/item/set/title", "ben", "applied", Some("Retitled")),
                change(3, "op-d", "task/item/set/title", "ben", "noEffect", Some("Retitled")),
            ],
            "waits_for": "R6",
        })
    );
}

#[test]
fn history_of_a_ticket_made_in_v2_says_it_waits_for_r6() {
    let repo = Repo::new("ticket-history-v2");
    let created = repo.nxs(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Made in v2",
        "--description",
        "Why it exists",
    ]);
    let ticket = json(&created);
    let key = ticket["key"].as_str().unwrap();

    let out = repo.nxs(&["ticket", "history", key]);
    let md = repo.nxs(&["ticket", "history", key, "--md"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out),
        json!({
            "key": key,
            "id": ticket["id"],
            "v1_id": null,
            "v1": null,
            "waits_for": "R6",
        })
    );
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert_eq!(
        stdout(&md),
        format!(
            "# {key} history\n\n\
             Made in v2: no history from v1.\n\n\
             The changes made in v2 wait for R6 (who signed a change).\n"
        )
    );
}

#[test]
fn history_md_lists_each_v1_op_with_its_author_and_time() {
    let repo = Repo::new("ticket-history-md");
    let key = repo.moved();

    let md = repo.nxs(&["ticket", "history", &key, "--md"]);

    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert_eq!(
        stdout(&md),
        format!(
            "# {key} history\n\n\
             Moved from v1 as `ab.1`.\n\n\
             - 2025-03-01T05:06:07Z ana: task/item/create/ (applied)\n\
             - 2025-03-03T05:06:07Z ben: task/item/set/title: \"Retitled\" (applied)\n\
             - 2025-03-04T05:06:07Z ben: task/item/set/title: \"Retitled\" (noEffect)\n\n\
             The changes made in v2 wait for R6 (who signed a change).\n"
        )
    );
}

#[test]
fn history_in_a_terminal_names_each_change_with_its_local_time_and_author() {
    let repo = Repo::new("ticket-history-screen");
    let key = repo.moved();

    let screen = repo.screen(&["ticket", "history", &key]);

    assert_eq!(
        screen,
        format!(
            "{key}  moved from v1 as ab.1\n\
             \n  \
             {}  ana  created\n  \
             {}  ben  title changed              Retitled\n  \
             {}  ben  title changed (no effect)  Retitled\n\
             \nThe changes made in v2 wait for R6 (who signed a change).\n",
            local("2025-03-01T05:06:07Z"),
            local("2025-03-03T05:06:07Z"),
            local("2025-03-04T05:06:07Z"),
        )
    );
}

#[test]
fn history_in_a_terminal_of_a_ticket_made_in_v2_says_it_waits_for_r6() {
    let repo = Repo::new("ticket-history-screen-v2");
    let created = repo.nxs(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Made in v2",
        "--description",
        "Why it exists",
    ]);
    let key = json(&created)["key"].as_str().unwrap().to_owned();

    let screen = repo.screen(&["ticket", "history", &key]);

    assert_eq!(
        screen,
        format!(
            "{key}  made in v2\n\
             \nThe changes made in v2 wait for R6 (who signed a change).\n"
        )
    );
}

#[test]
fn history_in_a_terminal_keeps_md_and_json_as_they_are() {
    let repo = Repo::new("ticket-history-screen-flags");
    let key = repo.moved();

    let md = repo.screen(&["ticket", "history", &key, "--md"]);
    let piped = repo.nxs(&["ticket", "history", &key, "--md"]);
    let json_ = repo.screen(&["ticket", "history", &key, "--json"]);

    assert_eq!(md, stdout(&piped));
    assert_eq!(json_, stdout(&repo.nxs(&["ticket", "history", &key])));
}

#[test]
fn history_of_an_unknown_key_is_key_not_found() {
    let repo = Repo::new("ticket-history-unknown");

    let out = repo.nxs(&["ticket", "history", "zz.9"]);

    assert_ne!(out.code, 0);
    assert_eq!(json(&out)["error"]["kind"], "key_not_found");
}

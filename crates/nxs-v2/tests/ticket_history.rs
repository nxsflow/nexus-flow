//! `nxs ticket history <key>` (RFC 0002, "Commands, JSON and the seam"; RFC 0008, "The migration
//! records"), through `Engine::ticket_history`: a moved ticket's v1 part is every op record of
//! the ticket, oldest first, with its v1 author, time and change; a ticket made in v2 says that
//! its history waits for R6, with `v1` `null` rather than an empty list. `--md` says the same in
//! lines.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::testing::moved_ticket;
use serde_json::json;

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

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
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
                change(0, "op-a", "task/item/create/", "ana", "applied"),
                change(2, "op-c", "task/item/set/title", "ben", "applied"),
                change(3, "op-d", "task/item/set/title", "ben", "noEffect"),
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
             - 2025-03-03T05:06:07Z ben: task/item/set/title (applied)\n\
             - 2025-03-04T05:06:07Z ben: task/item/set/title (noEffect)\n\n\
             The changes made in v2 wait for R6 (who signed a change).\n"
        )
    );
}

#[test]
fn history_of_an_unknown_key_is_key_not_found() {
    let repo = Repo::new("ticket-history-unknown");

    let out = repo.nxs(&["ticket", "history", "zz.9"]);

    assert_ne!(out.code, 0);
    assert_eq!(json(&out)["error"]["kind"], "key_not_found");
}

//! `nxs ticket archive <key>...` and `nxs ticket unarchive <key>...` (RFC 0002, "Statuses,
//! closing and reopening"), with v1's cascades and v1's batch result: archiving cascades down a
//! closed epic only when all its children are closed, unarchiving cascades up to the parent.
//! Each prints `{"<verb>": [keys], "results": [{id, status, reason}]}` and exits 0, as v1's
//! `nxf archive --json` does; `--md` prints v1's lines.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs, scratch, stdout};
use serde_json::{json, Value};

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

    /// Creates a ticket of `kind`, under `parent` if given, and returns its key.
    fn ticket(&self, kind: &str, parent: Option<&str>) -> String {
        let mut args = vec![
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            "A ticket",
            "--description",
            "Why it exists",
            "-q",
        ];
        if let Some(parent) = parent {
            args.extend(["--parent", parent]);
        }
        let out = self.nxs(&args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out).trim().to_owned()
    }

    fn cancel(&self, key: &str) {
        let out = self.nxs(&["ticket", "close", key, "--reason", "No", "--as", "canceled"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
    }

    fn archived_at(&self, key: &str) -> Value {
        json(&self.nxs(&["ticket", "show", key]))["archived_at"].clone()
    }

    /// The JSON `nxs <args>` prints, after checking it exits with 0.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn archiving_an_epic_with_an_open_child_is_refused_and_changes_nothing() {
    let repo = Repo::new("ticket-archive-cli-open-child");
    let epic = repo.ticket("epic", None);
    let child = repo.ticket("feature", Some(&epic));
    repo.cancel(&epic);

    let printed = repo.ok(&["ticket", "archive", &epic]);

    assert_eq!(
        printed,
        json!({
            "archived": [],
            "results": [{"id": epic, "status": "failed", "reason": "has-open-descendants"}],
        })
    );
    assert_eq!(repo.archived_at(&epic), Value::Null);
    assert_eq!(repo.archived_at(&child), Value::Null);
}

#[test]
fn archive_cascades_down_and_unarchiving_a_child_unarchives_its_epic() {
    let repo = Repo::new("ticket-archive-cli-cascade");
    let epic = repo.ticket("epic", None);
    let child = repo.ticket("feature", Some(&epic));
    repo.cancel(&child);
    repo.cancel(&epic);

    let archived = repo.ok(&["ticket", "archive", &epic, "zz.9"]);
    assert_eq!(
        archived,
        json!({
            "archived": [epic, child],
            "results": [
                {"id": epic, "status": "archived", "reason": null},
                {"id": "zz.9", "status": "failed", "reason": "not-found"},
            ],
        })
    );
    assert!(repo.archived_at(&child).is_string());

    let out = repo.nxs(&["ticket", "unarchive", &child]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        stdout(&out),
        format!(
            "{{\"unarchived\":[\"{epic}\",\"{child}\"],\"results\":[{{\"id\":\"{child}\",\"status\":\"unarchived\",\"reason\":null}}]}}\n"
        ),
        "v1's keys, in v1's order"
    );
    assert_eq!(repo.archived_at(&epic), Value::Null);
    assert_eq!(repo.archived_at(&child), Value::Null);
}

#[test]
fn the_markdown_lists_what_changed_and_each_refusal() {
    let repo = Repo::new("ticket-archive-cli-md");
    let done = repo.ticket("feature", None);
    repo.cancel(&done);
    let open = repo.ticket("feature", None);

    let out = repo.nxs(&["ticket", "archive", &done, &open, "--md"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        stdout(&out),
        format!("archived {done} (1 item)\nfailed {open}: not-closed\n"),
        "one item is singular"
    );

    let first = repo.ticket("feature", None);
    repo.cancel(&first);
    let second = repo.ticket("feature", None);
    repo.cancel(&second);
    let out = repo.nxs(&["ticket", "archive", &first, &second, "--md"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        stdout(&out),
        format!("archived {first}, {second} (2 items)\n"),
        "two items are plural"
    );

    let out = repo.nxs(&["ticket", "unarchive", &open, "--md"]);
    assert_eq!(
        stdout(&out),
        format!("nothing unarchived\nfailed {open}: not-archived\n")
    );
}

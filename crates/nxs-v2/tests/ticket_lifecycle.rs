//! `nxs ticket claim <key> [--assignee <identity>]`, `nxs ticket close <key> --reason <text | ->
//! [--as done|canceled|replaced] [--replaced-by <key>]` and `nxs ticket reopen <key> --reason
//! <text>` (RFC 0002, "Statuses, closing and reopening", "Who holds a ticket"): each writes one
//! change through the engine and prints the ticket as `nxs ticket show` prints it. A close
//! without a reason is `validation`, `done` without work `close_needs_work`, and `replaced`
//! without a replacement `close_needs_replacement`; a refusal writes nothing.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{json, nxs, options, scratch, stdout};
use serde_json::Value;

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

    /// Runs `nxs <args>` with `input` on stdin.
    fn nxs_stdin(&self, args: &[&str], input: &str) -> nxs_v2::Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs_v2::run_with_stdin(
            argv,
            &self.base.join("repo"),
            || Ok(options(&data)),
            &mut input.as_bytes(),
        )
    }

    /// Creates a feature titled `title` and returns its key.
    fn ticket(&self, title: &str) -> String {
        let out = self.nxs(&[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            title,
            "--description",
            "Why it exists",
            "-q",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out).trim().to_owned()
    }

    /// Creates a feature with an open PR and returns its key.
    fn linked(&self, title: &str) -> String {
        let key = self.ticket(title);
        let out = self.nxs(&[
            "ticket",
            "work",
            &key,
            "--pr",
            "https://github.com/o/r/pull/7",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        key
    }

    fn show(&self, key: &str) -> Value {
        json(&self.nxs(&["ticket", "show", key]))
    }

    /// The `kind` of the error object `nxs <args>` prints, after checking it exits with 1.
    fn refused(&self, args: &[&str]) -> String {
        let out = self.nxs(args);
        assert_eq!(out.code, 1, "{}", stdout(&out));
        json(&out)["error"]["kind"].as_str().unwrap().to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn claim_takes_the_ticket_and_prints_the_holder() {
    let repo = Repo::new("ticket-claim-cli");
    let key = repo.ticket("Claimed");

    let out = repo.nxs(&["ticket", "claim", &key]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed, repo.show(&key));
    assert_eq!(printed["status"], "in_progress");
    assert_eq!(printed["assignee"]["kind"], "member");
    assert_eq!(printed["assignee"]["role"], "owner");
    assert!(printed["assignee"]["id"].is_string());
}

#[test]
fn claim_takes_an_identity_with_its_prefix_only() {
    let repo = Repo::new("ticket-claim-cli-assignee");
    let key = repo.ticket("Claimed");

    let claimed = json(&repo.nxs(&["ticket", "claim", &key, "--assignee", "account:12345"]));

    assert_eq!(claimed["assignee"]["kind"], "person");
    assert_eq!(claimed["assignee"]["id"], "12345");
    assert_eq!(
        repo.refused(&["ticket", "claim", &key, "--assignee", "carsten"]),
        "validation"
    );
}

#[test]
fn close_closes_with_a_reason_and_prints_the_ticket() {
    let repo = Repo::new("ticket-close-cli");
    let key = repo.linked("Shipped");

    let out = repo.nxs(&["ticket", "close", &key, "--reason", "Shipped in #7"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed, repo.show(&key));
    assert_eq!(printed["status"], "closed");
    assert_eq!(printed["resolution"], "done");
    assert_eq!(printed["closing_comment"], "Shipped in #7");
    assert_eq!(printed["done"], true);
    assert!(printed["closed_at"].is_string());
}

#[test]
fn close_reads_its_reason_from_stdin() {
    let repo = Repo::new("ticket-close-cli-stdin");
    let key = repo.ticket("Dropped");

    let out = repo.nxs_stdin(
        &["ticket", "close", &key, "--reason", "-", "--as", "canceled"],
        "Not needed:\nthe owner dropped it.\n",
    );

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        json(&out)["closing_comment"],
        "Not needed:\nthe owner dropped it.\n"
    );
}

#[test]
fn close_without_a_reason_is_refused() {
    let repo = Repo::new("ticket-close-cli-reason");
    let key = repo.linked("Shipped");

    assert_eq!(repo.refused(&["ticket", "close", &key]), "validation");
    assert_eq!(
        repo.refused(&["ticket", "close", &key, "--reason", " "]),
        "validation"
    );
    assert_eq!(repo.show(&key)["status"], "open");
}

#[test]
fn done_without_work_and_replaced_without_a_replacement_have_their_codes() {
    let repo = Repo::new("ticket-close-cli-codes");
    let key = repo.ticket("Unlinked");

    assert_eq!(
        repo.refused(&["ticket", "close", &key, "--reason", "Shipped"]),
        "close_needs_work"
    );
    assert_eq!(
        repo.refused(&[
            "ticket", "close", &key, "--reason", "Dup", "--as", "replaced"
        ]),
        "close_needs_replacement"
    );
    assert_eq!(
        repo.refused(&["ticket", "close", &key, "--reason", "Dup", "--as", "dup"]),
        "validation"
    );
    assert_eq!(repo.show(&key)["status"], "open");
}

#[test]
fn close_as_replaced_names_the_replacement_and_show_prints_it() {
    let repo = Repo::new("ticket-close-cli-replaced");
    let key = repo.ticket("Duplicate");
    let other = repo.ticket("The original");

    let out = repo.nxs(&[
        "ticket",
        "close",
        &key,
        "--reason",
        "Duplicate of the original",
        "--as",
        "replaced",
        "--replaced-by",
        &other,
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["resolution"], "replaced");
    assert_eq!(json(&out)["replaced_by"], other.as_str());
    let md = stdout(&repo.nxs(&["--md", "ticket", "show", &key]));
    assert!(md.contains("- Resolution: replaced\n"), "{md}");
    assert!(md.contains(&format!("- Replaced by: {other}\n")), "{md}");
    assert!(
        md.contains("\n## Closing comment\n\nDuplicate of the original\n"),
        "{md}"
    );
}

#[test]
fn reopen_opens_the_ticket_again_with_the_reason_as_a_note() {
    let repo = Repo::new("ticket-reopen-cli");
    let key = repo.linked("Shipped");
    let closed = repo.nxs(&["ticket", "close", &key, "--reason", "Shipped"]);
    assert_eq!(closed.code, 0, "{}", stdout(&closed));

    let out = repo.nxs(&["ticket", "reopen", &key, "--reason", "It broke again"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed, repo.show(&key));
    assert_eq!(printed["status"], "open");
    assert_eq!(printed["resolution"], Value::Null);
    assert_eq!(printed["closed_at"], Value::Null);
    assert_eq!(printed["replaced_by"], Value::Null);
    assert_eq!(printed["work"].as_array().unwrap().len(), 1);
    assert_eq!(printed["notes"][0]["body"], "It broke again");
}

#[test]
fn reopen_needs_a_reason_and_a_closed_ticket() {
    let repo = Repo::new("ticket-reopen-cli-refused");
    let key = repo.ticket("Open");

    assert_eq!(repo.refused(&["ticket", "reopen", &key]), "validation");
    assert_eq!(
        repo.refused(&["ticket", "reopen", &key, "--reason", "Again"]),
        "validation"
    );
    assert_eq!(
        repo.refused(&["ticket", "reopen", "zy.99", "--reason", "Again"]),
        "key_not_found"
    );
}

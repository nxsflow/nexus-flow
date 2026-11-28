//! `nxs ticket update <key>` (RFC 0002, "Commands, JSON and the seam"): `--set <field>=<value>`
//! and the relation flags change a ticket's fields, edges and labels in one NoCentralDB change,
//! and the command prints the ticket as `nxs ticket show` prints it, which is what
//! `Engine::ticket_update` returns. A lone `-` reads the fields to set as one JSON object from
//! stdin. A field `nxs` writes itself, such as `key`, `createdBy` or `v1Id`, is refused with
//! `validation`, an edge to a key the space does not hold with `key_not_found`, and a refusal
//! writes nothing.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, TicketUpdate};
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

    fn nxs(&self, args: &[&str]) -> nxs_v2::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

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

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    /// Creates a ticket of `kind` titled `title`, and returns its key.
    fn create(&self, kind: &str, title: &str) -> String {
        let out = self.nxs(&[
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            title,
            "--description",
            "Why it exists",
            "-q",
        ]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out).trim().to_owned()
    }

    fn show(&self, key: &str) -> Value {
        let out = self.nxs(&["ticket", "show", key]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    /// The changes this device wrote that no relay has confirmed: every change, offline.
    fn changes(&self) -> u64 {
        let out = self.nxs(&["sync", "--status"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)["unconfirmed"].as_u64().unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn kind(out: &nxs_v2::Outcome) -> String {
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn several_flags_in_one_call_are_one_change_and_print_the_ticket_as_show_prints_it() {
    let repo = Repo::new("ticket-update-flags");
    let epic = repo.create("epic", "The epic");
    let dep = repo.create("chore", "A dependency");
    let other = repo.create("bug", "Another");
    let key = repo.create("feature", "A feature");
    let before = repo.changes();

    let out = repo.nxs(&[
        "ticket",
        "update",
        &key,
        "--set",
        "title=Renamed",
        "--set",
        "priority=P1",
        "--set",
        &format!("parent={epic}"),
        "--add-dep",
        &dep,
        "--add-contributes",
        &epic,
        "--add-mention",
        &other,
        "--add-label",
        "rfc",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(repo.changes(), before + 1, "one change");
    let ticket = json(&out);
    assert_eq!(ticket, repo.show(&key));
    assert_eq!(ticket["title"], "Renamed");
    assert_eq!(ticket["priority"], 1);
    assert_eq!(ticket["parent"], epic.as_str());
    assert_eq!(ticket["deps"][0]["key"], dep.as_str());
    assert_eq!(ticket["contributes_to"], json!([epic]));
    assert_eq!(ticket["mentions"], json!([other]));
    assert_eq!(ticket["labels"], json!(["rfc"]));
}

#[test]
fn the_remove_flags_take_back_what_the_add_flags_added() {
    let repo = Repo::new("ticket-update-remove-flags");
    let a = repo.create("chore", "A");
    let key = repo.create("feature", "A feature");
    let add = [
        "--add-dep",
        &a,
        "--add-contributes",
        &a,
        "--add-mention",
        &a,
        "--add-label",
        "rfc",
    ];
    let mut args = vec!["ticket", "update", &key];
    args.extend_from_slice(&add);
    assert_eq!(repo.nxs(&args).code, 0);

    let out = repo.nxs(&[
        "ticket",
        "update",
        &key,
        "--remove-dep",
        &a,
        "--remove-contributes",
        &a,
        "--remove-mention",
        &a,
        "--remove-label",
        "rfc",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let ticket = json(&out);
    for list in ["deps", "contributes_to", "mentions", "labels"] {
        assert_eq!(ticket[list], json!([]), "{list}");
    }
}

#[test]
fn the_cli_prints_what_the_engine_returns_for_the_same_update() {
    let repo = Repo::new("ticket-update-parity");
    let dep = repo.create("chore", "A dependency");
    let by_cli = repo.create("feature", "By the CLI");
    let by_engine = repo.create("feature", "By the engine");

    let out = repo.nxs(&[
        "ticket",
        "update",
        &by_cli,
        "--set",
        "design=The path",
        "--add-dep",
        &dep,
    ]);
    let returned = block_on(repo.engine().ticket_update(
        &by_engine,
        TicketUpdate {
            set: vec![("design".to_owned(), "The path".to_owned())],
            add_dep: vec![dep.clone()],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let cli = json(&out);
    let engine = repo.show(&returned.key);
    for field in ["design", "deps", "status", "type"] {
        assert_eq!(cli[field], engine[field], "{field}");
    }
    assert_eq!(engine["design"], returned.design.as_str());
    assert_eq!(engine["updated_at"], json!(returned.updated_at));
}

#[test]
fn a_field_nxs_writes_itself_is_validation_and_writes_nothing() {
    let repo = Repo::new("ticket-update-protected-cli");
    let key = repo.create("feature", "A feature");
    let before = repo.changes();

    for field in ["key", "createdBy", "v1Id"] {
        let out = repo.nxs(&[
            "ticket",
            "update",
            &key,
            "--set",
            "title=Changed",
            "--set",
            &format!("{field}=zz.1"),
        ]);
        assert_eq!(kind(&out), "validation", "{field}");
        let msg = json(&out)["error"]["msg"].as_str().unwrap().to_owned();
        assert!(msg.contains(field), "{msg}");
    }

    assert_eq!(repo.changes(), before, "nothing was written");
    assert_eq!(repo.show(&key)["title"], "A feature");
}

#[test]
fn an_edge_to_an_unknown_key_is_key_not_found_and_writes_nothing() {
    let repo = Repo::new("ticket-update-unknown-cli");
    let key = repo.create("feature", "A feature");
    let unknown = format!("{}.9", key.split('.').next().unwrap());
    let before = repo.changes();

    for flag in ["--add-dep", "--add-contributes", "--add-mention"] {
        let out = repo.nxs(&[
            "ticket",
            "update",
            &key,
            "--set",
            "title=Changed",
            flag,
            &unknown,
        ]);
        assert_eq!(kind(&out), "key_not_found", "{flag}");
    }

    assert_eq!(repo.changes(), before, "nothing was written");
    assert_eq!(repo.show(&key)["title"], "A feature");
}

#[test]
fn a_set_without_an_equals_sign_or_nothing_to_change_is_validation() {
    let repo = Repo::new("ticket-update-usage");
    let key = repo.create("feature", "A feature");

    let no_equals = repo.nxs(&["ticket", "update", &key, "--set", "title"]);
    let nothing = repo.nxs(&["ticket", "update", &key]);

    assert_eq!(kind(&no_equals), "validation");
    assert_eq!(kind(&nothing), "validation");
}

#[test]
fn a_dash_reads_the_fields_to_set_as_json_from_stdin() {
    let repo = Repo::new("ticket-update-stdin");
    let dep = repo.create("chore", "A dependency");
    let key = repo.create("feature", "A feature");

    let out = repo.nxs_stdin(
        &["ticket", "update", &key, "--add-dep", &dep, "-"],
        r#"{"description": "Line one\nLine two", "priority": 3, "due": null}"#,
    );
    let beside_set = repo.nxs_stdin(
        &["ticket", "update", &key, "--set", "title=X", "-"],
        r#"{"design": "The path"}"#,
    );
    let unknown = repo.nxs_stdin(&["ticket", "update", &key, "-"], r#"{"v1Id": "ab12.7x3k"}"#);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let ticket = json(&out);
    assert_eq!(ticket["description"], "Line one\nLine two");
    assert_eq!(ticket["priority"], 3);
    assert_eq!(ticket["deps"][0]["key"], dep.as_str());
    assert_eq!(kind(&beside_set), "validation");
    assert_eq!(kind(&unknown), "validation");
    assert_eq!(repo.show(&key)["design"], "");
}

#[test]
fn the_markdown_lists_what_it_contributes_to_and_mentions() {
    let repo = Repo::new("ticket-update-md");
    let a = repo.create("chore", "A");
    let b = repo.create("chore", "B");
    let key = repo.create("feature", "A feature");

    let out = repo.nxs(&[
        "ticket",
        "update",
        &key,
        "--add-contributes",
        &a,
        "--add-mention",
        &b,
        "--md",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let text = stdout(&out);
    assert!(text.contains(&format!("- Contributes to: {a}\n")), "{text}");
    assert!(text.contains(&format!("- Mentions: {b}\n")), "{text}");
}

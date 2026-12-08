//! `nxs ticket list` (RFC 0002, "Commands, JSON and the seam"): every flag of the RFC's `list`
//! becomes a field of `Engine::tickets`' `TicketQuery` (`--focus` and `--goal` in
//! `ticket_list_focus.rs`), and the command
//! prints what the engine returns. A ticket prints with the keys of a ticket in `list`, the first
//! ones of `show`'s record. Without `--limit` the answer is an array; with it, an object with the
//! items and the total, and with `--paginate` also the next page's token and whether a token
//! restarted, as v1's `list` printed them, its keys in v1's order: `items`, `next_token`,
//! `restarted`, `total` (the owner, NEX-256). JSON by default and a table with `--md`; the same
//! local copy prints the same bytes.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, NextPage, Ticket, TicketQuery};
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

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    fn tickets(&self, query: TicketQuery) -> NextPage {
        block_on(self.engine().tickets(query)).unwrap()
    }

    /// Creates a ticket of `kind` titled `title` with `args` besides, and returns its JSON.
    fn create(&self, kind: &str, title: &str, args: &[&str]) -> Value {
        let mut all = vec![
            "ticket",
            "create",
            "--type",
            kind,
            "--title",
            title,
            "--description",
            "Why it exists",
        ];
        all.extend_from_slice(args);
        let out = self.nxs(&all);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }

    /// `nxs ticket list <args>`, which must succeed, as JSON.
    fn list(&self, args: &[&str]) -> Value {
        let all: Vec<&str> = ["ticket", "list"].iter().chain(args).copied().collect();
        let out = self.nxs(&all);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A ticket as RFC 0002, "Commands, JSON and the seam", prints it in `list`.
fn row(t: &Ticket) -> Value {
    assert!(t.request.is_none() && t.derived.focus_goal.is_none());
    json!({
        "id": t.id,
        "key": t.key,
        "type": t.kind,
        "title": t.title,
        "status": t.status,
        "resolution": t.resolution,
        "priority": t.priority,
        "assignee": t.assignee.as_ref().map(|h| json!({ "kind": h.kind, "id": h.id, "role": h.role })),
        "parent": t.parent,
        "labels": t.labels,
        "due": t.due,
        "defer_until": t.defer_until,
        "created_at": t.created_at,
        "updated_at": t.updated_at,
        "closed_at": t.closed_at,
        "archived_at": t.archived_at,
        "request": null,
        "ready": t.derived.ready,
        "blocked": t.derived.blocked,
        "deferred": t.derived.deferred,
        "done": t.derived.done,
        "on_main": t.derived.on_main,
        "focus": t.derived.focus.map(|f| f.as_str()),
        "focus_goal": null,
        "flags": t.derived.flags,
    })
}

fn rows(page: &NextPage) -> Value {
    Value::Array(page.items.iter().map(row).collect())
}

fn kind(out: &nxs_v2::Outcome) -> String {
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn each_flag_is_a_field_of_the_query_and_list_prints_what_the_engine_returns() {
    let repo = Repo::new("ticket-list-flags");
    let epic = repo.create("epic", "Tickets", &[]);
    let epic_key = epic["key"].as_str().unwrap();
    repo.create(
        "feature",
        "List them",
        &["--parent", epic_key, "--label", "cli", "--priority", "P1"],
    );
    repo.create("question", "Which one?", &["--assignee", "account:someone"]);
    repo.create("bug", "A bug", &["--label", "cli"]);
    let owned = |f: fn(&mut TicketQuery)| {
        let mut query = TicketQuery::default();
        f(&mut query);
        query
    };

    let cases: Vec<(Vec<&str>, TicketQuery)> = vec![
        (vec![], TicketQuery::default()),
        (
            vec!["--status", "open"],
            owned(|q| q.status = Some("open".to_owned())),
        ),
        (
            vec!["--type", "bug", "--type", "question"],
            owned(|q| q.types = vec!["bug".to_owned(), "question".to_owned()]),
        ),
        (
            vec!["--label", "cli"],
            owned(|q| q.label = Some("cli".to_owned())),
        ),
        (
            vec!["--assignee", "account:someone"],
            owned(|q| q.assignee = Some("account:someone".to_owned())),
        ),
        (vec!["--owner"], owned(|q| q.owner = true)),
        (
            vec!["--sort", "rank"],
            owned(|q| q.sort = Some("rank".to_owned())),
        ),
    ];
    for (args, query) in cases {
        assert_eq!(repo.list(&args), rows(&repo.tickets(query)), "{args:?}");
    }
    let within = TicketQuery {
        within: Some(epic_key.to_owned()),
        ..TicketQuery::default()
    };
    let children = repo.tickets(within);
    assert_eq!(children.items.len(), 1);
    assert_eq!(repo.list(&["--in", epic_key]), rows(&children));
}

#[test]
fn a_limit_prints_the_items_and_the_total_and_paginate_the_token_and_restarted() {
    let repo = Repo::new("ticket-list-pages");
    for n in 1..=3 {
        repo.create("chore", &format!("Chore {n}"), &[]);
    }
    let head = repo.tickets(TicketQuery {
        limit: Some(2),
        ..TicketQuery::default()
    });

    assert_eq!(
        repo.list(&["--limit", "2"]),
        json!({ "items": rows(&head), "total": 3 })
    );

    let first = repo.list(&["--limit", "2", "--paginate"]);
    let token = first["next_token"].as_str().unwrap().to_owned();
    let engine_first = repo.tickets(TicketQuery {
        limit: Some(2),
        paginate: true,
        ..TicketQuery::default()
    });
    assert_eq!(
        first,
        json!({
            "items": rows(&engine_first),
            "total": 3,
            "next_token": engine_first.next_token,
            "restarted": false,
        })
    );
    let second = repo.list(&["--limit", "2", "--paginate", "--token", &token]);
    let engine_second = repo.tickets(TicketQuery {
        limit: Some(2),
        paginate: true,
        token: Some(token.clone()),
        ..TicketQuery::default()
    });
    assert_eq!(
        second,
        json!({ "items": rows(&engine_second), "total": 3, "next_token": null, "restarted": false })
    );
    assert_eq!(second["items"].as_array().unwrap().len(), 1);
}

#[test]
fn a_filter_that_names_nothing_is_refused_with_its_code() {
    let repo = Repo::new("ticket-list-refused");

    let cases: Vec<(Vec<&str>, &str)> = vec![
        (vec!["--status", "done"], "validation"),
        (vec!["--type", "story"], "validation"),
        (vec!["--sort", "priority"], "validation"),
        (vec!["--paginate"], "validation"),
        (vec!["--limit", "2", "--token", "x.1"], "validation"),
        (vec!["--in", "zz.9"], "key_not_found"),
    ];
    for (args, code) in cases {
        let all: Vec<&str> = ["ticket", "list"].iter().chain(&args).copied().collect();
        let out = repo.nxs(&all);
        assert_ne!(out.code, 0, "{args:?}");
        assert_eq!(kind(&out), code, "{args:?}");
    }
}

/// The golden file `name`, with what each test draws anew filled in for each ticket of `tickets`,
/// numbered from 1: its object id, its key and the time of its create.
fn golden(name: &str, tickets: &[&Value], token: Option<&str>) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let mut text =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    for (n, ticket) in tickets.iter().enumerate() {
        let n = n + 1;
        for field in ["id", "key", "created_at"] {
            text = text.replace(&format!("{{{field}_{n}}}"), ticket[field].as_str().unwrap());
        }
    }
    if let Some(token) = token {
        text = text.replace("{token}", token);
    }
    text
}

#[test]
fn the_same_local_copy_prints_the_same_bytes_as_the_golden_files() {
    let repo = Repo::new("ticket-list-golden");
    let first = repo.create(
        "feature",
        "List the tickets",
        &["--priority", "P2", "--label", "cli"],
    );
    let second = repo.create("question", "Which | order?", &[]);
    let tickets = [&first, &second];

    let json_first = repo.nxs(&["ticket", "list"]);
    let json_second = repo.nxs(&["ticket", "list"]);
    let md_first = repo.nxs(&["ticket", "list", "--md"]);
    let md_second = repo.nxs(&["--md", "ticket", "list"]);
    let page = repo.nxs(&["ticket", "list", "--limit", "1", "--paginate"]);
    let token = json(&page)["next_token"].as_str().unwrap().to_owned();
    let page_md = repo.nxs(&["ticket", "list", "--limit", "1", "--paginate", "--md"]);

    assert_eq!(
        stdout(&json_first),
        golden("ticket-list.json", &tickets, None)
    );
    assert_eq!(json_second.stdout, json_first.stdout);
    assert_eq!(stdout(&md_first), golden("ticket-list.md", &tickets, None));
    assert_eq!(md_second.stdout, md_first.stdout);
    assert_eq!(
        stdout(&page),
        golden("ticket-list-page.json", &tickets, Some(&token))
    );
    assert_eq!(
        stdout(&page_md),
        golden("ticket-list-page.md", &tickets, Some(&token))
    );
}

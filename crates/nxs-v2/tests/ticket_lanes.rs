//! `nxs ticket next`, `ready`, `blocked`, `deferred`, `closed`, `archived` and `recap` (RFC 0002,
//! "Commands, JSON and the seam"): v1's lanes, with v1's flags, each a `TicketQuery` with its
//! `lane` on `Engine::tickets`, and `next` also on `Engine::ticket_next`. Each prints its tickets
//! as `list` prints them: an array; `next` with `--limit` an object with the items and the total,
//! and with `--paginate` also the token and the restart, as `list` does. `recap` shows the ten
//! newest closes unless `--limit` says otherwise. JSON by default and a table with `--md`; the
//! same local copy prints the same bytes.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_seam::{Engine, NextPage, TicketQuery};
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

    /// `nxs <args>`, which must succeed, as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    /// Creates a ticket of `kind` titled `title` with `args` besides, and returns its key.
    fn create(&self, kind: &str, title: &str, args: &[&str]) -> String {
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
        self.ok(&all)["key"].as_str().unwrap().to_owned()
    }

    fn cancel(&self, key: &str) {
        self.ok(&[
            "ticket",
            "close",
            key,
            "--reason",
            "Not needed",
            "--as",
            "canceled",
        ]);
    }

    /// `nxs ticket <lane> <args>`, which must succeed, as JSON.
    fn lane(&self, lane: &str, args: &[&str]) -> Value {
        let all: Vec<&str> = ["ticket", lane].iter().chain(args).copied().collect();
        self.ok(&all)
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The keys of the tickets of an array of rows.
fn keys(rows: &Value) -> Vec<String> {
    rows.as_array()
        .unwrap()
        .iter()
        .map(|r| r["key"].as_str().unwrap().to_owned())
        .collect()
}

fn page_keys(page: &NextPage) -> Vec<String> {
    page.items.iter().map(|t| t.key.clone()).collect()
}

/// The lane `lane`, with what `more` sets besides.
fn query(lane: &str, more: impl FnOnce(&mut TicketQuery)) -> TicketQuery {
    let mut query = TicketQuery {
        lane: Some(lane.to_owned()),
        ..TicketQuery::default()
    };
    more(&mut query);
    query
}

fn some(text: &str) -> Option<String> {
    Some(text.to_owned())
}

#[test]
fn each_lane_flag_is_a_field_of_the_query_and_the_lane_prints_what_the_engine_returns() {
    let repo = Repo::new("ticket-lanes-flags");
    let epic = repo.create("epic", "Tickets", &["--priority", "P1"]);
    repo.ok(&["ticket", "claim", &epic]);
    let child = repo.create("feature", "Child", &["--parent", &epic, "--label", "cli"]);
    let blocker = repo.create("chore", "Blocker", &["--priority", "P0"]);
    repo.create("bug", "Blocked", &["--depends-on", &blocker]);
    repo.create("feature", "Later", &["--defer", "2027-03-01"]);
    let gone = repo.create("chore", "Gone", &[]);
    repo.cancel(&gone);
    let now = "2026-12-01T00:00:00Z";

    let cases: Vec<(&str, Vec<&str>, TicketQuery)> = vec![
        ("next", vec![], query("next", |_| {})),
        (
            "next",
            vec!["--now", now, "--sort", "id"],
            query("next", |q| {
                q.now = some(now);
                q.sort = some("id");
            }),
        ),
        (
            "next",
            vec!["--type", "feature", "--type", "chore"],
            query("next", |q| q.types = vec!["feature".into(), "chore".into()]),
        ),
        (
            "next",
            vec!["--in", &epic],
            query("next", |q| q.within = some(&epic)),
        ),
        (
            "next",
            vec!["--label", "cli"],
            query("next", |q| q.label = some("cli")),
        ),
        ("ready", vec![], query("ready", |_| {})),
        (
            "ready",
            vec!["--now", "2027-04-01", "--sort", "id"],
            query("ready", |q| {
                q.now = some("2027-04-01");
                q.sort = some("id");
            }),
        ),
        ("blocked", vec![], query("blocked", |_| {})),
        (
            "blocked",
            vec!["--sort", "id"],
            query("blocked", |q| q.sort = some("id")),
        ),
        ("deferred", vec![], query("deferred", |_| {})),
        (
            "deferred",
            vec!["--now", now, "--sort", "rank"],
            query("deferred", |q| {
                q.now = some(now);
                q.sort = some("rank");
            }),
        ),
        ("closed", vec![], query("closed", |_| {})),
        (
            "closed",
            vec!["--sort", "rank"],
            query("closed", |q| q.sort = some("rank")),
        ),
        ("archived", vec![], query("archived", |_| {})),
        (
            "archived",
            vec!["--sort", "id"],
            query("archived", |q| q.sort = some("id")),
        ),
        ("recap", vec![], query("recap", |q| q.limit = Some(10))),
        (
            "recap",
            vec!["--limit", "1", "--since", "2026-01-01"],
            query("recap", |q| {
                q.limit = Some(1);
                q.since = some("2026-01-01");
            }),
        ),
    ];
    for (lane, args, query) in cases {
        assert_eq!(
            keys(&repo.lane(lane, &args)),
            page_keys(&repo.tickets(query)),
            "{lane} {args:?}"
        );
    }
    assert_eq!(
        keys(&repo.lane("next", &[])),
        vec![epic.clone(), child, blocker.clone()]
    );
    assert_eq!(
        repo.lane("ready", &[])[0],
        repo.ok(&["ticket", "list", "--status", "open", "--sort", "rank"])
            .as_array()
            .unwrap()
            .iter()
            .find(|r| r["key"] == json!(blocker))
            .unwrap()
            .clone(),
        "a lane prints a ticket as list does"
    );
    let engine = repo.engine();
    assert_eq!(
        block_on(engine.ticket_next(TicketQuery::default())).unwrap(),
        block_on(engine.tickets(query("next", |_| {}))).unwrap(),
        "Engine::ticket_next is the lane next"
    );
}

#[test]
fn next_with_a_limit_prints_the_items_and_the_total_and_paginate_the_token() {
    let repo = Repo::new("ticket-lanes-pages");
    for n in 1..=3 {
        repo.create("chore", &format!("Chore {n}"), &[]);
    }

    let head = repo.lane("next", &["--limit", "2"]);
    assert_eq!(keys(&head["items"]).len(), 2);
    assert_eq!(head["total"], json!(3));
    assert!(head.get("next_token").is_none());

    let first = repo.lane("next", &["--limit", "2", "--paginate"]);
    let token = first["next_token"].as_str().unwrap().to_owned();
    assert_eq!(first["restarted"], json!(false));
    let second = repo.lane("next", &["--limit", "2", "--paginate", "--token", &token]);
    assert_eq!(keys(&second["items"]).len(), 1);
    assert_eq!(second["next_token"], Value::Null);
}

#[test]
fn recap_shows_the_ten_newest_closes_unless_a_limit_says_otherwise() {
    let repo = Repo::new("ticket-lanes-recap");
    for n in 1..=11 {
        let key = repo.create("chore", &format!("Chore {n}"), &[]);
        repo.cancel(&key);
    }

    assert_eq!(keys(&repo.lane("recap", &[])).len(), 10);
    assert_eq!(keys(&repo.lane("recap", &["--limit", "11"])).len(), 11);
    assert!(
        repo.lane("recap", &["--limit", "3"]).is_array(),
        "recap prints an array, as v1's did"
    );
}

#[test]
fn a_flag_a_lane_does_not_take_is_refused_with_its_code() {
    let repo = Repo::new("ticket-lanes-refused");

    let cases: Vec<Vec<&str>> = vec![
        vec!["next", "--sort", "defer"],
        vec!["next", "--now", "tomorrow"],
        vec!["next", "--paginate"],
        vec!["ready", "--sort", "closed"],
        vec!["deferred", "--sort", "closed"],
        vec!["closed", "--sort", "defer"],
        vec!["archived", "--sort", "closed"],
        vec!["recap", "--since", "last week"],
    ];
    for args in cases {
        let all: Vec<&str> = ["ticket"].iter().chain(&args).copied().collect();
        let out = repo.nxs(&all);
        assert_ne!(out.code, 0, "{args:?}");
        assert_eq!(
            json(&out)["error"]["kind"].as_str().unwrap(),
            "validation",
            "{args:?}"
        );
    }
}

/// The golden file `name`, with what each test draws anew filled in for each ticket of `tickets`,
/// numbered from 1: its object id, its key and the times of its create and its last change.
fn golden(name: &str, tickets: &[&Value]) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let mut text =
        fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()));
    for (n, ticket) in tickets.iter().enumerate() {
        let n = n + 1;
        for field in ["id", "key", "created_at", "updated_at"] {
            text = text.replace(&format!("{{{field}_{n}}}"), ticket[field].as_str().unwrap());
        }
    }
    text
}

#[test]
fn next_prints_the_same_bytes_as_the_golden_files() {
    let repo = Repo::new("ticket-lanes-golden");
    let leaf = repo.create("feature", "Claimed leaf", &["--priority", "P2"]);
    repo.ok(&["ticket", "claim", &leaf, "--assignee", "account:someone"]);
    let epic = repo.create("epic", "Started epic", &["--priority", "P3"]);
    repo.ok(&["ticket", "claim", &epic, "--assignee", "account:someone"]);
    let child = repo.create("bug", "Its | child", &["--parent", &epic]);
    let open = repo.create("chore", "Open", &["--priority", "P0"]);
    let show = |key: &str| repo.ok(&["ticket", "show", key]);
    let (leaf, epic, child, open) = (show(&leaf), show(&epic), show(&child), show(&open));
    let tickets = [&leaf, &epic, &child, &open];

    let json_first = repo.nxs(&["ticket", "next"]);
    let json_second = repo.nxs(&["ticket", "next"]);
    let md = repo.nxs(&["ticket", "next", "--md"]);

    assert_eq!(stdout(&json_first), golden("ticket-next.json", &tickets));
    assert_eq!(json_second.stdout, json_first.stdout);
    assert_eq!(stdout(&md), golden("ticket-next.md", &tickets));
}

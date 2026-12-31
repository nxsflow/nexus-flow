//! NXS-149: `nxs goal list [--status <status>]... [--all]` and `nxs goal show <goal>` (RFC 0005,
//! "Public surfaces this RFC brings"). `list` prints the goals as `Engine::goals` gives them, the
//! goals in focus in their order with their 1-based `position`, then the proposed and later ones;
//! `--all` adds the reached and dropped ones and `--status` keeps the statuses it names. `tickets`
//! is a number in `list` and a list in `show`, each ticket with RFC 0002's `id`, `key`, `title`,
//! `status`, `ready`, `done` and `on_main`, and `requests` is `[]`. JSON by default, Markdown with
//! `--md`, and the same local copy prints the same bytes as the golden files.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::{Engine, GoalFilter};
use serde_json::{json, Value};

/// A repository with a coordination space, set up by a person's device.
struct Repo {
    base: PathBuf,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let repo = Repo {
            base: scratch(test),
        };
        repo.ok(&["init"]);
        repo.ok(&["space", "create-coordination", "--name", "app"]);
        repo
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.base.join("repo"), args)
    }

    /// `nxs <args>`, which must succeed, as JSON.
    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn engine(&self) -> Engine {
        let setup = options(&self.base.join("data"));
        block_on(Engine::open_with(&self.base.join("repo"), setup)).unwrap()
    }

    /// Adds a goal with `args` besides, and returns its key.
    fn goal(&self, title: &str, args: &[&str]) -> String {
        let mut all = vec![
            "goal",
            "add",
            "--coordination",
            "--consumer",
            "app",
            "--title",
            title,
        ];
        all.extend_from_slice(args);
        self.ok(&all)["key"].as_str().unwrap().to_owned()
    }

    /// Creates a feature that serves `goal`, and returns its key.
    fn ticket(&self, title: &str, goal: &str) -> String {
        let key = self.ok(&[
            "ticket",
            "create",
            "--type",
            "feature",
            "--title",
            title,
            "--description",
            "Why it exists",
        ])["key"]
            .as_str()
            .unwrap()
            .to_owned();
        self.ok(&["ticket", "ref", &key, "--serves", goal]);
        key
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn keys(listed: &Value) -> Vec<&str> {
    listed
        .as_array()
        .unwrap()
        .iter()
        .map(|g| g["key"].as_str().unwrap())
        .collect()
}

/// The keys of `object` in the order the printed `text` holds them.
fn printed_order<'a>(object: &'a Value, text: &str) -> Vec<&'a str> {
    let mut keys: Vec<(usize, &str)> = object
        .as_object()
        .unwrap()
        .keys()
        .map(|key| (text.find(&format!("\"{key}\":")).unwrap(), key.as_str()))
        .collect();
    keys.sort();
    keys.into_iter().map(|(_, key)| key).collect()
}

#[test]
fn list_prints_what_engine_goals_gives_in_order_with_position_and_a_ticket_count() {
    let repo = Repo::new("goal-list-cli");
    let later = repo.goal("Later", &[]);
    let second = repo.goal("Second", &["--focus"]);
    let first = repo.goal("First", &["--focus", "--before", &second]);
    let dropped = repo.goal("Dropped", &[]);
    repo.ok(&["goal", "status", &dropped, "dropped"]);
    repo.ticket("Serves the first", &first);

    let out = repo.nxs(&["goal", "list"]);
    let all = repo.ok(&["goal", "list", "--all"]);
    let named = repo.ok(&["goal", "list", "--status", "dropped", "--status", "later"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let listed = json(&out);
    assert_eq!(keys(&listed), [first.as_str(), second.as_str(), &later]);
    assert_eq!(
        keys(&all),
        [first.as_str(), second.as_str(), &later, &dropped]
    );
    assert_eq!(keys(&named), [later.as_str(), &dropped]);
    let positions: Vec<&Value> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|g| &g["position"])
        .collect();
    assert_eq!(positions, [&json!(1), &json!(2), &Value::Null]);
    assert_eq!(listed[0]["tickets"], 1);
    assert_eq!(listed[1]["tickets"], 0);
    assert_eq!(
        printed_order(&listed[0], &stdout(&out)),
        [
            "id",
            "key",
            "title",
            "space",
            "consumer",
            "contributors",
            "moved_to",
            "moved_from",
            "reached_when",
            "target_date",
            "status",
            "position",
            "status_at",
            "status_comment",
            "status_by",
            "owner",
            "created_at",
            "created_by",
            "conflict",
            "tickets",
        ]
    );
    let engine = block_on(repo.engine().goals(&GoalFilter::default())).unwrap();
    for (printed, goal) in listed.as_array().unwrap().iter().zip(&engine) {
        assert_eq!(printed["id"], goal.id.as_str());
        assert_eq!(printed["key"], goal.key.as_str());
        assert_eq!(printed["status"], goal.status.as_str());
        assert_eq!(printed["position"], json!(goal.position));
        assert_eq!(printed["tickets"], json!(goal.tickets));
    }
}

#[test]
fn show_prints_the_goal_with_its_tickets_as_a_list_and_no_requests() {
    let repo = Repo::new("goal-show-cli");
    let goal = repo.goal("Ship v2", &["--focus", "--description", "Why."]);
    let ticket = repo.ticket("Serves it", &goal);

    let out = repo.nxs(&["goal", "show", &goal]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let shown = json(&out);
    let detail = block_on(repo.engine().goal(&goal)).unwrap();
    let served = &detail.tickets.unwrap()[0];
    assert_eq!(shown["key"], goal.as_str());
    assert_eq!(shown["description"], "Why.");
    assert_eq!(shown["position"], 1);
    assert_eq!(
        shown["tickets"],
        json!([{
            "id": served.id,
            "key": ticket,
            "title": "Serves it",
            "status": served.status,
            "ready": served.ready,
            "done": served.done,
            "on_main": served.on_main,
        }])
    );
    assert_eq!(shown["requests"], json!([]));
    assert_eq!(
        printed_order(&shown["tickets"][0], &stdout(&out)),
        ["id", "key", "title", "status", "ready", "done", "on_main"]
    );
}

#[test]
fn show_of_an_unknown_goal_and_list_of_an_unknown_status_are_refused() {
    let repo = Repo::new("goal-show-cli-refused");

    let missing = repo.nxs(&["goal", "show", "zz.9"]);
    let unknown = repo.nxs(&["goal", "list", "--status", "done"]);

    assert_eq!(missing.code, 1, "{}", stdout(&missing));
    assert_eq!(json(&missing)["error"]["kind"], "goal_not_found");
    assert_ne!(unknown.code, 0, "{}", stdout(&unknown));
}

/// The golden file `name`, with what each run draws anew filled in.
fn golden(name: &str, fills: &[(&str, &str)]) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let mut text = fs::read_to_string(path).unwrap();
    for (placeholder, value) in fills {
        text = text.replace(placeholder, value);
    }
    text
}

#[test]
fn the_same_local_copy_prints_the_same_bytes_as_the_golden_files() {
    let repo = Repo::new("goal-golden");
    let goal = repo.goal(
        "Ship v2",
        &[
            "--focus",
            "--reached-when",
            "v2 is released",
            "--description",
            "Why it matters.",
        ],
    );
    let later = repo.goal("Docs", &[]);
    let ticket = repo.ticket("Serves it", &goal);

    let list = repo.nxs(&["goal", "list"]);
    let list_again = repo.nxs(&["goal", "list"]);
    let list_md = repo.nxs(&["goal", "list", "--md"]);
    let show = repo.nxs(&["goal", "show", &goal]);
    let show_again = repo.nxs(&["goal", "show", &goal]);
    let show_md = repo.nxs(&["goal", "show", &goal, "--md"]);

    let listed = json(&list);
    let shown = json(&show);
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let (id, later_id, member) = (
        text(&listed[0]["id"]),
        text(&listed[1]["id"]),
        text(&listed[0]["created_by"]),
    );
    let (at, later_at) = (text(&listed[0]["status_at"]), text(&listed[1]["status_at"]));
    let ticket_id = text(&shown["tickets"][0]["id"]);
    let fills = [
        ("<ticket-id>", ticket_id.as_str()),
        ("<ticket>", ticket.as_str()),
        ("<later-id>", later_id.as_str()),
        ("<later-at>", later_at.as_str()),
        ("<later>", later.as_str()),
        ("<id>", id.as_str()),
        ("<key>", goal.as_str()),
        ("<member>", member.as_str()),
        ("<at>", at.as_str()),
    ];
    assert_eq!(stdout(&list), stdout(&list_again));
    assert_eq!(stdout(&show), stdout(&show_again));
    assert_eq!(stdout(&list), golden("goal-list.json", &fills));
    assert_eq!(stdout(&list_md), golden("goal-list.md", &fills));
    assert_eq!(stdout(&show), golden("goal-show.json", &fills));
    assert_eq!(stdout(&show_md), golden("goal-show.md", &fills));
}

#[test]
fn status_and_edit_print_the_goal_with_its_tickets_as_show_does() {
    let repo = Repo::new("goal-status-edit-tickets");
    let goal = repo.goal("Ship v2", &[]);
    repo.ticket("Serves it", &goal);

    let status = repo.ok(&["goal", "status", &goal, "focus", "--comment", "Now"]);
    let after_status = repo.ok(&["goal", "show", &goal]);
    let edited = repo.ok(&["goal", "edit", &goal, "--title", "Ship v2 soon"]);
    let after_edit = repo.ok(&["goal", "show", &goal]);

    assert_eq!(status["tickets"].as_array().map(Vec::len), Some(1));
    assert_eq!(status, after_status);
    assert_eq!(edited["tickets"].as_array().map(Vec::len), Some(1));
    assert_eq!(edited, after_edit);
}

//! NXS-640: moving a goal to the coordination, and its contributors (RFC 0013, "Goals", "Moving a
//! goal to the coordination"). `nxs goal move <goal> --consumer <repository> [--contributor
//! <repository> …]` creates the goal in the coordination space with the repository goal's title,
//! description, `reachedWhen`, status and rank and `movedFrom`, and sets the repository goal
//! `moved` with `movedTo`. Tickets that served the old goal are left as they are: a reader follows
//! `movedTo`, so they serve the coordination goal and rank by it. There is no move back:
//! `goal_move_is_one_way`. A coordination goal lists its contributors; `nxs goal add
//! --contributor` and `nxs goal contributor add` add them, and none is removed.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, options, scratch, stdout};
use nexus_flow_facade::{testing, DeviceKeys};
use serde_json::Value;

/// A repository whose member, in the data directory beside it, has run `nxs init`.
struct Repo {
    base: PathBuf,
    data: &'static str,
}

impl Repo {
    /// A repository a person's device set up, in `data/`.
    fn device(test: &str) -> Repo {
        let repo = Repo {
            base: scratch(test),
            data: "data",
        };
        let out = repo.nxs(&["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        repo
    }

    /// A repository pm set up: an agent paired into the device's account, with its own data
    /// directory `agent/`.
    fn agent(test: &str) -> Repo {
        let base = scratch(test);
        let device = options(&base.join("data"));
        let agent = options(&base.join("agent"));
        let DeviceKeys::File(keys) = &agent.keys else {
            panic!("a test keeps its keys in a file")
        };
        block_on(testing::paired_agent_data_dir(
            &device.data,
            device.keys.clone(),
            &agent.data,
            keys,
        ));
        let repo = Repo {
            base,
            data: "agent",
        };
        let out = repo.nxs(&["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        repo
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        let data = self.base.join(self.data);
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs::run(argv, &self.repo(), || Ok(options(&data)))
    }

    /// `nxs <args>` printed for a person at a terminal.
    fn pretty(&self, args: &[&str]) -> String {
        let data = self.base.join(self.data);
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        let out = nxs::run_in(
            nxs::Terminal::new(true, None, |_| None),
            argv,
            &self.repo(),
            || Ok(options(&data)),
        );
        assert_eq!(out.code, 0, "{}", stdout(&out));
        stdout(&out)
    }

    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn error(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 1, "{args:?}: {}", stdout(&out));
        json(&out)["error"].clone()
    }

    fn with_coordination(self) -> Repo {
        self.ok(&["space", "create-coordination", "--name", "app"]);
        self
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn titles(listed: &Value) -> Vec<(String, String, String)> {
    listed
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["space"].as_str().unwrap().to_owned(),
                g["title"].as_str().unwrap().to_owned(),
                g["status"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

/// A repository with a coordination, `app` in it, and a repository goal in focus; returns the
/// repository and the goal as added.
fn with_goal(test: &str) -> (Repo, Value) {
    let repo = Repo::device(test).with_coordination();
    let goal = repo.ok(&[
        "goal",
        "add",
        "--title",
        "Ship the beta",
        "--description",
        "Why it matters.",
        "--reached-when",
        "0.704 is out",
        "--focus",
    ]);
    (repo, goal)
}

#[test]
fn move_creates_the_goal_in_the_coordination_and_marks_the_repository_goal_moved() {
    let (repo, local) = with_goal("goal-move");
    let id = local["id"].as_str().unwrap();
    let key = local["key"].as_str().unwrap();

    let moved = repo.ok(&[
        "goal",
        "move",
        key,
        "--consumer",
        "app",
        "--contributor",
        "app",
    ]);

    assert_eq!(moved["space"], "coordination", "{moved}");
    assert_eq!(moved["title"], "Ship the beta");
    assert_eq!(moved["description"], "Why it matters.");
    assert_eq!(moved["reached_when"], "0.704 is out");
    assert_eq!(moved["status"], "focus");
    assert_eq!(moved["position"], 1);
    assert_eq!(moved["consumer"], "app");
    assert_eq!(moved["contributors"], serde_json::json!(["app"]));
    assert_eq!(moved["moved_from"]["repository"], "app");
    assert_eq!(moved["moved_from"]["key"], key);
    assert_eq!(moved["moved_to"], Value::Null);
    assert_ne!(moved["id"], local["id"]);

    let old = repo.ok(&["goal", "show", id]);
    assert_eq!(old["status"], "moved", "{old}");
    assert_eq!(old["space"], "repository");
    assert_eq!(old["position"], Value::Null);
    assert_eq!(old["moved_to"]["key"], moved["key"]);
    assert_eq!(old["moved_to"]["title"], "Ship the beta");

    let listed = repo.ok(&["goal", "list"]);
    assert_eq!(
        titles(&listed),
        [(
            "coordination".to_owned(),
            "Ship the beta".to_owned(),
            "focus".to_owned()
        )],
        "a moved goal is left out of the list"
    );
    let all = repo.ok(&["goal", "list", "--all"]);
    assert!(
        titles(&all).contains(&(
            "repository".to_owned(),
            "Ship the beta".to_owned(),
            "moved".to_owned()
        )),
        "{all}"
    );
}

#[test]
fn what_nxs_goal_move_prints_for_a_person_names_both_goals() {
    let (repo, local) = with_goal("goal-move-pretty");
    let key = local["key"].as_str().unwrap();

    let printed = repo.pretty(&["goal", "move", key, "--consumer", "app"]);

    let first = printed.lines().next().unwrap();
    assert!(first.contains("moved goal"), "{printed}");
    assert!(first.contains(key), "{printed}");
    assert!(first.contains("to the coordination space"), "{printed}");
}

#[test]
fn a_ticket_that_served_the_moved_goal_serves_the_coordination_goal_and_ranks_by_it() {
    let (repo, local) = with_goal("goal-move-tickets");
    let id = local["id"].as_str().unwrap();
    let ticket = repo.ok(&[
        "ticket",
        "create",
        "--type",
        "feature",
        "--title",
        "Release notes",
        "--description",
        "Why it exists",
    ])["key"]
        .as_str()
        .unwrap()
        .to_owned();
    repo.ok(&["ticket", "ref", &ticket, "--serves", id]);

    let moved = repo.ok(&["goal", "move", id, "--consumer", "app"]);
    let focused = repo.ok(&["ticket", "list", "--focus"]);
    let shown = repo.ok(&["goal", "show", moved["id"].as_str().unwrap()]);
    let served = repo.ok(&["ticket", "list", "--goal", moved["id"].as_str().unwrap()]);

    let items = focused.as_array().unwrap();
    assert_eq!(items.len(), 1, "{focused}");
    assert_eq!(items[0]["key"], ticket.as_str());
    assert_eq!(items[0]["focus_goal"]["key"], moved["key"]);
    assert_eq!(items[0]["focus_goal"]["title"], "Ship the beta");
    let tickets: Vec<&str> = shown["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert_eq!(tickets, [ticket.as_str()]);
    assert_eq!(served.as_array().unwrap().len(), 1, "{served}");
    let reference = &repo.ok(&["ticket", "show", &ticket])["references"][0];
    assert_eq!(
        reference["id"], id,
        "the stored reference is never rewritten"
    );
}

#[test]
fn a_move_is_one_way() {
    let (repo, local) = with_goal("goal-move-one-way");
    let key = local["key"].as_str().unwrap();
    let moved = repo.ok(&["goal", "move", key, "--consumer", "app"]);

    let back = repo.error(&[
        "goal",
        "move",
        moved["id"].as_str().unwrap(),
        "--consumer",
        "app",
    ]);
    let again = repo.error(&[
        "goal",
        "move",
        local["id"].as_str().unwrap(),
        "--consumer",
        "app",
    ]);
    let no_consumer = repo.ok(&["goal", "add", "--title", "Faster sync"]);
    let without = repo.error(&["goal", "move", no_consumer["id"].as_str().unwrap()]);
    let unknown = repo.error(&[
        "goal",
        "move",
        no_consumer["id"].as_str().unwrap(),
        "--consumer",
        "nowhere",
    ]);

    assert_eq!(back["kind"], "goal_move_is_one_way", "{back}");
    assert_eq!(again["kind"], "conflict", "{again}");
    assert!(
        again["msg"]
            .as_str()
            .unwrap()
            .contains(moved["key"].as_str().unwrap()),
        "{again}"
    );
    assert!(
        without["kind"] == "validation" || without["kind"] == "usage",
        "{without}"
    );
    assert_eq!(unknown["kind"], "not_found", "{unknown}");
    let still = repo.ok(&["goal", "show", no_consumer["id"].as_str().unwrap()]);
    assert_eq!(still["status"], "later", "a refused move writes nothing");
}

#[test]
fn a_moved_goal_takes_no_other_status_and_none_sets_moved_by_hand() {
    let (repo, local) = with_goal("goal-move-status");
    let other = repo.ok(&["goal", "add", "--title", "Faster sync"]);
    repo.ok(&[
        "goal",
        "move",
        local["key"].as_str().unwrap(),
        "--consumer",
        "app",
    ]);

    let refocus = repo.error(&["goal", "status", local["id"].as_str().unwrap(), "focus"]);
    let by_hand = repo.error(&["goal", "status", other["key"].as_str().unwrap(), "moved"]);

    assert_eq!(refocus["kind"], "validation", "{refocus}");
    assert_eq!(by_hand["kind"], "validation", "{by_hand}");
    assert!(
        by_hand["msg"].as_str().unwrap().contains("nxs goal move"),
        "{by_hand}"
    );
}

#[test]
fn a_coordination_goal_lists_its_contributors_and_none_is_removed() {
    let repo = Repo::device("goal-contributors").with_coordination();
    let shared = repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--contributor",
        "app",
        "--title",
        "One sign-in for the group",
    ]);
    assert_eq!(
        shared["contributors"],
        serde_json::json!(["app"]),
        "{shared}"
    );
    let key = shared["key"].as_str().unwrap();

    let again = repo.ok(&["goal", "contributor", "add", key, "app"]);
    let unknown = repo.error(&["goal", "contributor", "add", key, "nowhere"]);
    let local = repo.ok(&["goal", "add", "--title", "Ship the beta"]);
    let on_local = repo.error(&[
        "goal",
        "contributor",
        "add",
        local["id"].as_str().unwrap(),
        "app",
    ]);
    let flag_alone = repo.error(&["goal", "add", "--contributor", "app", "--title", "Faster"]);

    assert_eq!(
        again["contributors"],
        serde_json::json!(["app"]),
        "added once"
    );
    assert_eq!(unknown["kind"], "not_found", "{unknown}");
    assert_eq!(on_local["kind"], "validation", "{on_local}");
    assert_eq!(flag_alone["kind"], "validation", "{flag_alone}");
    let listed = repo.ok(&["goal", "list", "--coordination"]);
    assert_eq!(listed[0]["contributors"], serde_json::json!(["app"]));
    assert_eq!(local["contributors"], serde_json::json!([]));
}

#[test]
fn a_request_that_names_a_repository_goal_says_to_move_it_first() {
    let (repo, local) = with_goal("goal-move-request");

    let refused = repo.error(&[
        "request",
        "create",
        "--to",
        "app",
        "--title",
        "Webhook",
        "--goal",
        local["id"].as_str().unwrap(),
    ]);

    assert_eq!(refused["kind"], "validation", "{refused}");
    assert!(
        refused["msg"].as_str().unwrap().contains("nxs goal move"),
        "{refused}"
    );
}

#[test]
fn pm_moves_a_proposed_goal_and_adds_a_contributor() {
    let repo = Repo::agent("goal-move-pm").with_coordination();
    let proposed = repo.ok(&["goal", "add", "--title", "Faster sync"]);
    assert_eq!(proposed["status"], "proposed", "{proposed}");

    let moved = repo.ok(&[
        "goal",
        "move",
        proposed["key"].as_str().unwrap(),
        "--consumer",
        "app",
    ]);
    let added = repo.ok(&[
        "goal",
        "contributor",
        "add",
        moved["id"].as_str().unwrap(),
        "app",
    ]);

    assert_eq!(moved["status"], "proposed", "{moved}");
    assert_eq!(moved["space"], "coordination");
    assert_eq!(added["contributors"], serde_json::json!(["app"]));
}

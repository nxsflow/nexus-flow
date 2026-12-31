//! NXS-640: goals in the repository space (RFC 0013, "Goals"). `nxs goal add` without a flag
//! writes a goal into the checkout's repository space, which needs no coordination space, and
//! names that space in what it prints; `--coordination` writes into the coordination space and
//! needs `--consumer <repository>`. `nxs goal list` gives the repository's goals, then the
//! coordination's, each with its `space`; `--coordination` gives only the coordination's. A goal
//! is named by key in the repository space first, then in the coordination; a key both hold is
//! refused with `ambiguous_key`, naming both goals with their titles. The repository's keys share
//! one numbering with its tickets. A ticket may serve a repository goal, and focus ranks by the
//! repository's goals in focus before the coordination's. A request serves a coordination goal
//! only.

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

fn keys(listed: &Value) -> Vec<(String, String)> {
    listed
        .as_array()
        .unwrap()
        .iter()
        .map(|g| {
            (
                g["space"].as_str().unwrap().to_owned(),
                g["title"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

#[test]
fn a_goal_added_without_a_flag_lives_in_the_repository_space_without_a_coordination() {
    let repo = Repo::device("goal-repo-alone");

    let added = repo.ok(&["goal", "add", "--title", "Ship the beta"]);

    assert_eq!(added["space"], "repository", "{added}");
    assert_eq!(added["status"], "later");
    assert_eq!(added["consumer"], Value::Null);
    assert_eq!(added["tickets"], serde_json::json!([]));
    let key = added["key"].as_str().unwrap().to_owned();
    let focused = repo.ok(&["goal", "status", &key, "focus"]);
    assert_eq!(focused["position"], 1);
    let edited = repo.ok(&["goal", "edit", &key, "--reached-when", "0.704 is out"]);
    assert_eq!(edited["reached_when"], "0.704 is out");
    let listed = repo.ok(&["goal", "list"]);
    assert_eq!(
        keys(&listed),
        [("repository".into(), "Ship the beta".into())]
    );
    assert_eq!(repo.ok(&["goal", "show", &key])["space"], "repository");
}

#[test]
fn what_nxs_goal_add_prints_for_a_person_names_the_space_it_wrote_to() {
    let repo = Repo::device("goal-repo-pretty").with_coordination();

    let local = repo.pretty(&["goal", "add", "--title", "Ship the beta"]);
    let shared = repo.pretty(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--title",
        "One sign-in for the group",
    ]);

    assert!(
        local
            .lines()
            .next()
            .unwrap()
            .contains("to the repository space"),
        "{local}"
    );
    assert!(
        shared
            .lines()
            .next()
            .unwrap()
            .contains("to the coordination space"),
        "{shared}"
    );
}

#[test]
fn a_coordination_goal_names_its_consumer_and_needs_one() {
    let repo = Repo::device("goal-repo-consumer").with_coordination();

    let refused = repo.error(&[
        "goal",
        "add",
        "--coordination",
        "--title",
        "One sign-in for the group",
    ]);
    let unknown = repo.error(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "nowhere",
        "--title",
        "One sign-in for the group",
    ]);
    let added = repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--title",
        "One sign-in for the group",
    ]);

    assert_eq!(refused["kind"], "validation", "{refused}");
    assert!(
        refused["msg"].as_str().unwrap().contains("consumer"),
        "{refused}"
    );
    assert_eq!(unknown["kind"], "not_found", "{unknown}");
    assert_eq!(added["space"], "coordination", "{added}");
    assert_eq!(added["consumer"], "app");
    let local = repo.error(&[
        "goal",
        "add",
        "--consumer",
        "app",
        "--title",
        "Ship the beta",
    ]);
    assert_eq!(local["kind"], "validation", "{local}");
}

#[test]
fn a_person_adds_the_consumer_to_a_coordination_goal_that_has_none() {
    let repo = Repo::device("goal-repo-edit-consumer").with_coordination();
    let added = repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--title",
        "One sign-in for the group",
    ]);
    let key = added["key"].as_str().unwrap();

    let edited = repo.ok(&["goal", "edit", key, "--consumer", "app"]);

    assert_eq!(edited["consumer"], "app");
    let local = repo.ok(&["goal", "add", "--title", "Ship the beta"]);
    let refused = repo.error(&[
        "goal",
        "edit",
        local["id"].as_str().unwrap(),
        "--consumer",
        "app",
    ]);
    assert_eq!(refused["kind"], "validation", "{refused}");
}

#[test]
fn nxs_goal_list_gives_the_repository_s_goals_then_the_coordination_s() {
    let repo = Repo::device("goal-repo-list").with_coordination();
    repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--focus",
        "--title",
        "One sign-in for the group",
    ]);
    repo.ok(&["goal", "add", "--focus", "--title", "Ship the beta"]);
    repo.ok(&["goal", "add", "--title", "Faster sync"]);

    let listed = repo.ok(&["goal", "list"]);
    let shared = repo.ok(&["goal", "list", "--coordination"]);

    assert_eq!(
        keys(&listed),
        [
            ("repository".into(), "Ship the beta".into()),
            ("repository".into(), "Faster sync".into()),
            ("coordination".into(), "One sign-in for the group".into()),
        ]
    );
    let positions: Vec<&Value> = listed
        .as_array()
        .unwrap()
        .iter()
        .map(|g| &g["position"])
        .collect();
    assert_eq!(positions, [&Value::from(1), &Value::Null, &Value::from(1)]);
    assert_eq!(
        keys(&shared),
        [("coordination".into(), "One sign-in for the group".into())]
    );
}

#[test]
fn a_key_both_spaces_hold_is_ambiguous_and_names_both_goals_with_their_titles() {
    let repo = Repo::device("goal-repo-ambiguous").with_coordination();
    let local = repo.ok(&["goal", "add", "--title", "Ship the beta"]);
    let shared = repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--title",
        "One sign-in for the group",
    ]);
    assert_eq!(
        local["key"], shared["key"],
        "one member's first goal in each space has the same key"
    );
    let key = local["key"].as_str().unwrap();

    let refused = repo.error(&["goal", "show", key]);
    let status = repo.error(&["goal", "status", key, "focus"]);
    let chosen = repo.ok(&["goal", "show", key, "--coordination"]);

    assert_eq!(refused["kind"], "ambiguous_key", "{refused}");
    let msg = refused["msg"].as_str().unwrap();
    assert!(msg.contains("Ship the beta"), "{msg}");
    assert!(msg.contains("One sign-in for the group"), "{msg}");
    assert!(msg.contains("--coordination"), "{msg}");
    assert_eq!(status["kind"], "ambiguous_key", "{status}");
    assert_eq!(chosen["title"], "One sign-in for the group");
    assert_eq!(
        repo.ok(&["goal", "show", local["id"].as_str().unwrap()])["title"],
        "Ship the beta"
    );
}

#[test]
fn an_existing_coordination_goal_is_named_as_before() {
    let repo = Repo::device("goal-repo-before").with_coordination();
    let shared = repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--title",
        "One sign-in for the group",
    ]);
    let key = shared["key"].as_str().unwrap();

    let focused = repo.ok(&["goal", "status", key, "focus"]);

    assert_eq!(focused["space"], "coordination");
    assert_eq!(focused["position"], 1);
}

#[test]
fn the_repository_s_goal_keys_share_one_numbering_with_its_tickets() {
    let repo = Repo::device("goal-repo-keys");
    let ticket = repo.ok(&[
        "ticket",
        "create",
        "--title",
        "Webhook",
        "--type",
        "feature",
        "--description",
        "Why it exists",
    ]);

    let goal = repo.ok(&["goal", "add", "--title", "Ship the beta"]);

    let number = |key: &Value| -> u64 {
        key.as_str()
            .unwrap()
            .rsplit_once('.')
            .unwrap()
            .1
            .parse()
            .unwrap()
    };
    assert_eq!(number(&goal["key"]), number(&ticket["key"]) + 1);
    let next = repo.ok(&[
        "ticket",
        "create",
        "--title",
        "Refunds",
        "--type",
        "feature",
        "--description",
        "Why it exists",
    ]);
    assert_eq!(number(&next["key"]), number(&goal["key"]) + 1);
}

#[test]
fn a_ticket_serves_a_repository_goal_and_ranks_by_it_before_the_coordination_s() {
    let repo = Repo::device("goal-repo-focus").with_coordination();
    let shared = repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--focus",
        "--title",
        "One sign-in for the group",
    ]);
    let local = repo.ok(&["goal", "add", "--focus", "--title", "Ship the beta"]);
    let first = repo.ok(&[
        "ticket",
        "create",
        "--title",
        "Sign-in page",
        "--type",
        "feature",
        "--description",
        "Why it exists",
    ]);
    let second = repo.ok(&[
        "ticket",
        "create",
        "--title",
        "Release notes",
        "--type",
        "feature",
        "--description",
        "Why it exists",
    ]);
    let (first, second) = (
        first["key"].as_str().unwrap().to_owned(),
        second["key"].as_str().unwrap().to_owned(),
    );
    repo.ok(&[
        "ticket",
        "ref",
        &first,
        "--serves",
        shared["id"].as_str().unwrap(),
    ]);
    repo.ok(&[
        "ticket",
        "ref",
        &second,
        "--serves",
        local["id"].as_str().unwrap(),
    ]);

    let focused = repo.ok(&["ticket", "list", "--focus"]);
    let shown = repo.ok(&["goal", "show", local["id"].as_str().unwrap()]);

    let order: Vec<&str> = focused
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert_eq!(order, [second.as_str(), first.as_str()], "{focused}");
    let goal_of = |key: &str| {
        focused
            .as_array()
            .unwrap()
            .iter()
            .find(|t| t["key"] == key)
            .unwrap()["focus_goal"]["title"]
            .clone()
    };
    assert_eq!(goal_of(&second), "Ship the beta");
    assert_eq!(goal_of(&first), "One sign-in for the group");
    let served: Vec<&str> = shown["tickets"]
        .as_array()
        .unwrap()
        .iter()
        .map(|t| t["key"].as_str().unwrap())
        .collect();
    assert_eq!(served, [second.as_str()]);
}

#[test]
fn a_request_serves_a_coordination_goal_only() {
    let repo = Repo::device("goal-repo-request").with_coordination();
    let local = repo.ok(&["goal", "add", "--title", "Ship the beta"]);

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
    let msg = refused["msg"].as_str().unwrap();
    assert!(msg.contains("coordination goal"), "{msg}");
    assert!(msg.contains("Ship the beta"), "{msg}");
}

#[test]
fn pm_adds_a_proposed_repository_goal_without_a_coordination() {
    let repo = Repo::agent("goal-repo-agent");

    let proposed = repo.ok(&["goal", "add", "--title", "Ship the beta"]);
    let key = proposed["key"].as_str().unwrap().to_owned();
    let reworded = repo.ok(&["goal", "edit", &key, "--title", "Ship the 0.704 beta"]);
    let focus = repo.error(&["goal", "status", &key, "focus"]);

    assert_eq!(proposed["space"], "repository");
    assert_eq!(proposed["status"], "proposed");
    assert_eq!(reworded["title"], "Ship the 0.704 beta");
    assert_eq!(focus["kind"], "goal_change_needs_a_person", "{focus}");
}

#[test]
fn nxs_prime_lists_the_repository_s_goals_before_the_coordination_s() {
    let repo = Repo::device("goal-repo-prime").with_coordination();
    repo.ok(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--focus",
        "--title",
        "One sign-in for the group",
    ]);
    repo.ok(&["goal", "add", "--focus", "--title", "Ship the beta"]);

    let primed = repo.ok(&["prime"]);

    let text = primed["goals"].to_string();
    let local = text
        .find("Ship the beta")
        .expect("the repository goal is primed");
    let shared = text
        .find("One sign-in for the group")
        .expect("the coordination goal is primed");
    assert!(local < shared, "{text}");
}

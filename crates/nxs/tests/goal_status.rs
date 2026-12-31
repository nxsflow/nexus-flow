//! NEX-146: `nxs goal status` and `nxs goal edit` (RFC 0005, "Status", "The order of the goals in
//! focus", "Public surfaces this RFC brings"). A person's device sets any status, with `--before`
//! or `--after` for a goal it puts into focus and `--comment` for the reason, and `goal edit`
//! changes a goal's text and moves a goal in focus with `--first`, `--last`, `--before` or
//! `--after`. pm, an agent, fails `goal_change_needs_a_person` for any status but `proposed` and
//! for every move. Both print the goal as `nxs goal show` prints one, as their engine
//! counterparts return it. There is no command that deletes a goal.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, options, scratch, stdout};
use nexus_flow_facade::{testing, DeviceKeys, Engine, GoalStatus, StatusChange};
use serde_json::Value;

/// A repository with a coordination space, set up by the member in the data directory beside it.
struct Repo {
    base: PathBuf,
    data: &'static str,
}

impl Repo {
    /// A repository a person's device set up, in `data/`.
    fn device(test: &str) -> Repo {
        Repo {
            base: scratch(test),
            data: "data",
        }
        .set_up()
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
        Repo {
            base,
            data: "agent",
        }
        .set_up()
    }

    fn set_up(self) -> Repo {
        let out = self.nxs(&["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        let out = self.nxs(&["space", "create-coordination", "--name", "app"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        self
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        let data = self.base.join(self.data);
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs::run(argv, &self.repo(), || Ok(options(&data)))
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    /// Adds a goal, in focus last when `focus`, and returns its key.
    fn add(&self, title: &str, focus: bool) -> String {
        let mut args = vec![
            "goal",
            "add",
            "--coordination",
            "--consumer",
            "app",
            "--title",
            title,
        ];
        if focus {
            args.push("--focus");
        }
        let out = self.nxs(&args);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        json(&out)["key"].as_str().unwrap().to_owned()
    }

    fn ok(&self, args: &[&str]) -> Value {
        let out = self.nxs(args);
        assert_eq!(out.code, 0, "{args:?}: {}", stdout(&out));
        json(&out)
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join(self.data)),
        ))
        .unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn kind(out: &nxs::Outcome) -> String {
    assert_eq!(out.code, 1, "{}", stdout(out));
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn status_sets_a_status_with_a_comment_and_prints_the_goal_as_show_does() {
    let repo = Repo::device("goal-status-cli");
    let key = repo.add("Win 20 paying customers", true);

    let out = repo.nxs(&[
        "goal",
        "status",
        &key,
        "reached",
        "--comment",
        "20 paying on 2027-03-02",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let goal = json(&out);
    let text = stdout(&out);
    assert_eq!(goal["key"], key.as_str());
    assert_eq!(goal["status"], "reached");
    assert_eq!(goal["position"], Value::Null);
    assert_eq!(goal["status_comment"], "20 paying on 2027-03-02");
    assert_eq!(goal["conflict"], Value::Null, "NEX-209");
    let mut keys: Vec<(usize, &str)> = goal
        .as_object()
        .unwrap()
        .keys()
        .map(|key| (text.find(&format!("\"{key}\":")).unwrap(), key.as_str()))
        .collect();
    keys.sort();
    let keys: Vec<&str> = keys.into_iter().map(|(_, key)| key).collect();
    assert_eq!(
        keys,
        [
            "id",
            "key",
            "title",
            "space",
            "consumer",
            "contributors",
            "moved_to",
            "moved_from",
            "description",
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
            "requests",
        ]
    );
}

#[test]
fn status_focus_goes_last_or_before_or_after_a_goal_in_focus() {
    let repo = Repo::device("goal-status-cli-focus");
    let first = repo.add("First", true);
    let second = repo.add("Second", true);
    let last = repo.add("Last", false);
    let before = repo.add("Before second", false);
    let after = repo.add("After first", false);

    let placed = repo.ok(&["goal", "status", &last, "focus"]);
    assert_eq!(placed["position"], 3);
    let placed = repo.ok(&["goal", "status", &before, "focus", "--before", &second]);
    assert_eq!(placed["position"], 2);
    let placed = repo.ok(&["goal", "status", &after, "focus", "--after", &first]);
    assert_eq!(placed["position"], 2);
}

#[test]
fn status_refuses_a_place_without_focus_and_a_status_it_does_not_know() {
    let repo = Repo::device("goal-status-cli-refused");
    let first = repo.add("First", true);
    let later = repo.add("Later", false);

    let placed = repo.nxs(&["goal", "status", &later, "dropped", "--after", &first]);
    let both = repo.nxs(&[
        "goal", "status", &later, "focus", "--before", &first, "--after", &first,
    ]);
    let unknown = repo.nxs(&["goal", "status", &later, "done"]);
    let missing = repo.nxs(&["goal", "status", "zz.9", "later"]);

    assert_eq!(kind(&placed), "validation");
    assert_eq!(kind(&both), "validation");
    assert_eq!(kind(&unknown), "validation");
    assert_eq!(kind(&missing), "goal_not_found");
}

#[test]
fn edit_moves_a_goal_in_focus_and_changes_its_text() {
    let repo = Repo::device("goal-edit-cli");
    let a = repo.add("A", true);
    let b = repo.add("B", true);
    let c = repo.add("C", true);

    assert_eq!(repo.ok(&["goal", "edit", &c, "--first"])["position"], 1);
    assert_eq!(repo.ok(&["goal", "edit", &c, "--last"])["position"], 3);
    assert_eq!(
        repo.ok(&["goal", "edit", &c, "--before", &b])["position"],
        2
    );
    assert_eq!(repo.ok(&["goal", "edit", &a, "--after", &b])["position"], 3);

    let edited = repo.ok(&[
        "goal",
        "edit",
        &b,
        "--title",
        "B, retitled",
        "--description",
        "Why it matters.",
        "--reached-when",
        "It is checked",
    ]);
    assert_eq!(edited["title"], "B, retitled");
    assert_eq!(edited["description"], "Why it matters.");
    assert_eq!(edited["reached_when"], "It is checked");
    assert_eq!(edited["position"], 2, "C, B, A after the moves");
}

#[test]
fn edit_takes_one_place_and_needs_something_to_change() {
    let repo = Repo::device("goal-edit-cli-refused");
    let a = repo.add("A", true);
    let later = repo.add("Later", false);

    let two = repo.nxs(&["goal", "edit", &a, "--first", "--last"]);
    let nothing = repo.nxs(&["goal", "edit", &a]);
    let not_in_focus = repo.nxs(&["goal", "edit", &later, "--first"]);

    assert_eq!(kind(&two), "validation");
    assert_eq!(kind(&nothing), "validation");
    assert_eq!(kind(&not_in_focus), "validation");
}

#[test]
fn pm_fails_goal_change_needs_a_person_for_any_status_but_proposed_and_for_every_move() {
    let repo = Repo::agent("goal-status-cli-pm");
    let key = repo.add("Proposed by pm", false);

    for status in ["focus", "later", "reached", "dropped"] {
        let out = repo.nxs(&["goal", "status", &key, status]);
        assert_eq!(kind(&out), "goal_change_needs_a_person", "{status}");
    }
    let moved = repo.nxs(&["goal", "edit", &key, "--first"]);
    assert_eq!(kind(&moved), "goal_change_needs_a_person");

    let proposed = repo.ok(&[
        "goal",
        "status",
        &key,
        "proposed",
        "--comment",
        "Still open",
    ]);
    assert_eq!(proposed["status"], "proposed");
    let edited = repo.ok(&[
        "goal",
        "edit",
        &key,
        "--reached-when",
        "A second team ships",
    ]);
    assert_eq!(edited["reached_when"], "A second team ships");
}

#[test]
fn there_is_no_command_that_deletes_a_goal_and_a_dropped_goal_stays_readable() {
    let repo = Repo::device("goal-status-cli-dropped");
    let key = repo.add("Written by mistake", false);

    let delete = repo.nxs(&["goal", "delete", &key]);
    assert_ne!(delete.code, 0);

    let dropped = repo.ok(&["goal", "status", &key, "dropped"]);
    assert_eq!(dropped["status"], "dropped");
    let read = repo.ok(&["goal", "edit", &key, "--reached-when", "Never"]);
    assert_eq!(read["title"], "Written by mistake");
    assert_eq!(read["status"], "dropped");
}

#[test]
fn the_commands_print_what_their_engine_counterparts_return() {
    let repo = Repo::device("goal-status-cli-parity");
    let key = repo.add("A goal", false);

    let printed = repo.ok(&["goal", "status", &key, "later", "--comment", "Not now"]);
    let returned = block_on(repo.engine().goal_status(
        &key,
        StatusChange {
            status: GoalStatus::Later,
            place: None,
            comment: Some("Not now".to_owned()),
        },
    ))
    .unwrap();

    assert_eq!(printed["id"], returned.id.as_str());
    assert_eq!(printed["status"], returned.status.as_str());
    assert_eq!(printed["status_comment"], "Not now");
    assert_eq!(printed["status_by"], returned.status_by.unwrap().as_str());
    assert_eq!(printed["tickets"], Value::Array(Vec::new()));
}

#[test]
fn markdown_names_the_goal_and_its_new_status() {
    let repo = Repo::device("goal-status-cli-md");
    let key = repo.add("A goal", true);

    let out = repo.nxs(&[
        "--md",
        "goal",
        "status",
        &key,
        "later",
        "--comment",
        "Not now",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let text = stdout(&out);
    assert!(text.starts_with(&format!("# {key} · A goal\n")), "{text}");
    assert!(text.contains("- Status: later\n"), "{text}");
    assert!(text.contains("- Status comment: Not now\n"), "{text}");
}

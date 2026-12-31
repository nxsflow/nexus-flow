//! NEX-145: `nxs goal add` (RFC 0005, "Where goals live", "The goal", "Status", "Public surfaces
//! this RFC brings"). A person's device adds a goal `later`, or `focus` last or next to a goal in
//! focus with `--focus`; pm, an agent, adds it `proposed`, and `--focus` fails with
//! `goal_change_needs_a_person` and writes nothing. Without `[space] coordination`, `--coordination`
//! fails with `no_coordination_space`, naming `nxs space create-coordination`. It prints the goal
//! as `nxs goal show` prints one, the same as its `Engine::goal_add` counterpart returns it.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, options, scratch, stdout};
use nexus_flow_facade::{testing, DeviceKeys, Engine, Goal, NewGoal};
use serde_json::{json, Value};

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

    fn with_coordination(self) -> Repo {
        let out = self.nxs(&["space", "create-coordination", "--name", "app"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        self
    }

    /// The member nxs runs as.
    fn me(&self) -> String {
        let members = json(&self.nxs(&["member", "list"]));
        members
            .as_array()
            .unwrap()
            .iter()
            .find(|m| m["role"] == "owner")
            .expect("the member that ran nxs init has the owner record")["member"]
            .as_str()
            .unwrap()
            .to_owned()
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

fn error(out: &nxs::Outcome) -> (String, String) {
    assert_eq!(out.code, 1, "{}", stdout(out));
    let error = &json(out)["error"];
    (
        error["kind"].as_str().unwrap().to_owned(),
        error["msg"].as_str().unwrap().to_owned(),
    )
}

/// The goal as `nxs goal add` prints it, from what the seam returns.
fn printed(goal: &Goal) -> Value {
    json!({
        "id": goal.id,
        "key": goal.key,
        "title": goal.title,
        "space": goal.space.as_str(),
        "consumer": goal.consumer,
        "contributors": goal.contributors,
        "moved_to": goal.moved_to.as_ref().map(|to| json!({ "id": to.id, "key": to.key, "title": to.title })),
        "moved_from": goal.moved_from.as_ref().map(|from| json!({ "repository": from.repository, "key": from.key, "id": from.id })),
        "description": goal.description,
        "reached_when": goal.reached_when,
        "target_date": goal.target_date,
        "status": goal.status.as_str(),
        "position": goal.position,
        "status_at": goal.status_at,
        "status_comment": goal.status_comment,
        "status_by": goal.status_by,
        "owner": goal.owner,
        "created_at": goal.created_at,
        "created_by": goal.created_by,
        "conflict": goal.conflict,
        "tickets": goal.tickets.map(|_| Vec::<Value>::new()),
        "requests": [],
    })
}

#[test]
fn a_device_adds_a_goal_later_with_every_flag_and_prints_it_as_show_does() {
    let repo = Repo::device("goal-add-later").with_coordination();
    let me = repo.me();
    fs::write(repo.repo().join("why.md"), "Revenue proves the product.\n").unwrap();
    let owner = format!("member:{me}");

    let out = repo.nxs(&[
        "goal",
        "add",
        "--title",
        "Win 20 paying customers for nexflow.it",
        "--description-file",
        "why.md",
        "--reached-when",
        "20 customers pay a monthly plan",
        "--owner",
        &owner,
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let goal = json(&out);
    let text = stdout(&out);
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
            "requests"
        ]
    );
    assert_eq!(goal["title"], "Win 20 paying customers for nexflow.it");
    assert_eq!(goal["description"], "Revenue proves the product.\n");
    assert_eq!(goal["reached_when"], "20 customers pay a monthly plan");
    assert_eq!(goal["owner"], owner.as_str());
    assert_eq!(goal["status"], "later");
    assert_eq!(goal["position"], Value::Null);
    assert_eq!(goal["created_by"], me.as_str());
    assert_eq!(goal["status_by"], me.as_str());
    assert_eq!(goal["status_at"], goal["created_at"]);
    assert_eq!(goal["conflict"], Value::Null, "NEX-209");
    assert_eq!(goal["tickets"], json!([]));
    assert_eq!(goal["requests"], json!([]));
}

#[test]
fn a_device_adds_a_goal_in_focus_last_or_before_and_after_another() {
    let repo = Repo::device("goal-add-focus").with_coordination();

    let first = json(&repo.nxs(&["goal", "add", "--title", "First", "--focus"]));
    let second = json(&repo.nxs(&["goal", "add", "--title", "Second", "--focus"]));
    let key = first["key"].as_str().unwrap();
    let before = json(&repo.nxs(&[
        "goal", "add", "--title", "Before", "--focus", "--before", key,
    ]));
    let after = json(&repo.nxs(&["goal", "add", "--title", "After", "--focus", "--after", key]));

    assert_eq!(first["status"], "focus");
    assert_eq!(first["position"], 1);
    assert_eq!(second["position"], 2);
    assert_eq!(before["position"], 1);
    assert_eq!(after["position"], 3);
}

#[test]
fn a_place_needs_focus_and_names_a_goal_in_focus() {
    let repo = Repo::device("goal-add-place").with_coordination();
    let later = json(&repo.nxs(&["goal", "add", "--title", "Later"]));
    let key = later["key"].as_str().unwrap();

    let without_focus = repo.nxs(&["goal", "add", "--title", "Placed", "--before", key]);
    let both = repo.nxs(&[
        "goal", "add", "--title", "Placed", "--focus", "--before", key, "--after", key,
    ]);
    let not_in_focus = repo.nxs(&[
        "goal", "add", "--title", "Placed", "--focus", "--after", key,
    ]);
    let unknown = repo.nxs(&[
        "goal", "add", "--title", "Placed", "--focus", "--after", "zz.9",
    ]);

    assert_eq!(error(&without_focus).0, "validation");
    assert_eq!(error(&both).0, "validation");
    assert_eq!(error(&not_in_focus).0, "validation");
    assert_eq!(error(&unknown).0, "goal_not_found");
}

#[test]
fn pm_adds_a_goal_proposed() {
    let repo = Repo::agent("goal-add-pm").with_coordination();

    let out = repo.nxs(&["goal", "add", "--title", "A second team runs its factory"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let goal = json(&out);
    assert_eq!(goal["status"], "proposed");
    assert_eq!(goal["position"], Value::Null);
    assert_eq!(goal["created_by"], repo.me().as_str());
}

#[test]
fn pm_adding_a_goal_in_focus_fails_goal_change_needs_a_person_and_writes_nothing() {
    let repo = Repo::agent("goal-add-pm-focus").with_coordination();

    let refused = repo.nxs(&["goal", "add", "--title", "In focus at once", "--focus"]);
    let next = json(&repo.nxs(&["goal", "add", "--title", "Proposed"]));

    assert_eq!(error(&refused).0, "goal_change_needs_a_person");
    assert!(
        next["key"].as_str().unwrap().ends_with(".1"),
        "nothing was written: {next}"
    );
}

/// A goal of the group needs the coordination space; one of the repository's own does not (RFC
/// 0013, "Goals").
#[test]
fn without_a_coordination_space_a_coordination_goal_fails_no_coordination_space() {
    let repo = Repo::device("goal-add-no-coordination");

    let (kind, msg) = error(&repo.nxs(&[
        "goal",
        "add",
        "--coordination",
        "--consumer",
        "app",
        "--title",
        "Nowhere",
    ]));

    assert_eq!(kind, "no_coordination_space");
    assert!(msg.contains("nxs space create-coordination"), "{msg}");
}

#[test]
fn the_command_prints_what_its_engine_counterpart_returns() {
    let repo = Repo::device("goal-add-parity").with_coordination();
    let goal = NewGoal {
        title: "Ship it".to_owned(),
        description: Some("Because.".to_owned()),
        reached_when: Some("It shipped".to_owned()),
        ..NewGoal::default()
    };
    let added = block_on(repo.engine().goal_add(goal)).unwrap();

    let out = repo.nxs(&[
        "goal",
        "add",
        "--title",
        "Ship it",
        "--description",
        "Because.",
        "--reached-when",
        "It shipped",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let mut cli = json(&out);
    let mut expected = printed(&added);
    for key in ["id", "key", "status_at", "created_at"] {
        expected[key] = cli[key].take();
        cli[key] = expected[key].clone();
    }
    assert_eq!(cli, expected);
}

#[test]
fn markdown_names_the_goal_its_status_and_its_description() {
    let repo = Repo::device("goal-add-md").with_coordination();

    let out = repo.nxs(&[
        "--md",
        "goal",
        "add",
        "--title",
        "First",
        "--focus",
        "--description",
        "Why it matters.",
    ]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let text = stdout(&out);
    assert!(text.starts_with("# "), "{text}");
    assert!(text.contains(" · First\n"), "{text}");
    assert!(text.contains("- Status: focus, position 1\n"), "{text}");
    assert!(text.ends_with("\nWhy it matters.\n"), "{text}");
}

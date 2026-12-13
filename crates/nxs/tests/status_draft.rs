//! `nxs status draft` (RFC 0007, "Writing a note"): the period from the options, else the newest
//! note no note corrects, else 24 hours; the day in the time zone; the lines gathered from the
//! tickets closed and changed in the period, the decisions dated in it, the owner's queue and the
//! flagged tickets; the health the rule computes and the goals it went by; and the template's path
//! and whether it exists. It prints what `Engine::status_draft` returns, and the same copy, period
//! and options print the same bytes. `works` stays empty, and no pull request is gathered.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::{DraftOptions, Engine, ItemTarget, StatusDraft};
use serde_json::Value;

const SINCE: &str = "2000-01-01T00:00:00Z";
const NOW: &str = "2999-01-01T00:00:00Z";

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

    fn draft(&self, options: DraftOptions) -> StatusDraft {
        block_on(self.engine().status_draft(&options)).unwrap()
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
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The draft over the whole history, in UTC.
fn whole() -> DraftOptions {
    DraftOptions {
        since: Some(SINCE.to_owned()),
        time_zone: Some("UTC".to_owned()),
        now: Some(NOW.to_owned()),
        ..DraftOptions::default()
    }
}

const WHOLE: [&str; 8] = [
    "status",
    "draft",
    "--since",
    SINCE,
    "--now",
    NOW,
    "--time-zone",
    "UTC",
];

/// The lines of a printed draft as `(kind, position, label)`.
fn lines(printed: &Value) -> Vec<(String, u64, String)> {
    printed["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|i| {
            (
                i["kind"].as_str().unwrap().to_owned(),
                i["position"].as_u64().unwrap(),
                i["target"]["label"].as_str().unwrap_or("").to_owned(),
            )
        })
        .collect()
}

/// The lines of a draft the engine returns as `(kind, position, label)`.
fn engine_lines(draft: &StatusDraft) -> Vec<(String, u64, String)> {
    draft
        .items
        .iter()
        .map(|i| {
            let label = match &i.target {
                Some(ItemTarget::Ticket(t)) => t.label.clone(),
                Some(ItemTarget::Decision(d)) => d.label.clone(),
                None => String::new(),
            };
            (
                i.kind.name().unwrap().to_owned(),
                u64::from(i.position),
                label,
            )
        })
        .collect()
}

#[test]
fn the_draft_gathers_its_lines_by_kind_and_prints_what_the_engine_returns() {
    let repo = Repo::new("status-draft-lines");
    let shipped = repo.create("feature", "Shipped", &[]);
    repo.ok(&[
        "ticket",
        "work",
        &shipped,
        "--pr",
        "https://github.com/o/r/pull/7",
    ]);
    repo.ok(&["ticket", "close", &shipped, "--reason", "Shipped in #7"]);
    let question = repo.create("question", "Which one?", &[]);
    let first = repo.create("bug", "First of a cycle", &[]);
    let second = repo.create("bug", "Second of a cycle", &["--depends-on", &first]);
    repo.ok(&["ticket", "update", &first, "--add-dep", &second]);
    let decision = repo.ok(&[
        "decision",
        "add",
        "--title",
        "Notes point at tickets",
        "--topic",
        "status",
        "--why",
        "A reader follows the line to its ticket",
        "--instead-of",
        "Free text only",
        "--decided-by",
        "Carsten",
    ]);
    let handle = decision["handle"].as_str().unwrap().to_owned();

    let printed = repo.ok(&WHOLE);
    let draft = repo.draft(whole());

    let mut changed: Vec<String> = lines(&printed)
        .into_iter()
        .filter(|(kind, _, _)| kind == "changed")
        .map(|(_, _, label)| label)
        .collect();
    assert_eq!(changed.remove(0), shipped, "the closed ticket comes first");
    changed.sort();
    let mut open = vec![question.clone(), first.clone(), second.clone()];
    open.sort();
    assert_eq!(changed, open);
    let of = |kind: &str| -> Vec<(u64, String)> {
        lines(&printed)
            .into_iter()
            .filter(|(k, _, _)| k == kind)
            .map(|(_, p, l)| (p, l))
            .collect()
    };
    assert_eq!(of("waits"), [(1, question.clone())]);
    assert_eq!(of("decided"), [(1, handle.clone())]);
    let mut blocked: Vec<String> = of("blocked").into_iter().map(|(_, l)| l).collect();
    blocked.sort();
    let mut cycle = vec![first.clone(), second.clone()];
    cycle.sort();
    assert_eq!(blocked, cycle);
    assert!(of("works").is_empty(), "works stays empty");
    let items = printed["items"].as_array().unwrap();
    assert!(items.iter().all(|i| i["target"]["kind"] != "pr"));
    let closed = &items[0];
    assert_eq!(closed["text"], "Shipped");
    assert_eq!(closed["target"]["kind"], "ticket");
    assert_eq!(closed["target"]["status"], "closed");
    assert_eq!(closed["target"]["done"], true);
    assert_eq!(closed["target"]["space"], Value::Null);
    assert_eq!(closed["target"]["state"], "ok");
    assert_eq!(closed["open"], Value::Null);
    let waits = items.iter().find(|i| i["kind"] == "waits").unwrap();
    assert_eq!(waits["open"], true);
    let decided = items.iter().find(|i| i["kind"] == "decided").unwrap();
    assert_eq!(decided["target"]["handle"], handle.as_str());
    assert_eq!(decided["target"]["in_force"], true);

    assert_eq!(lines(&printed), engine_lines(&draft));
    assert_eq!(printed["space"], draft.space.as_str());
    assert_eq!(printed["since"], SINCE);
    assert_eq!(printed["until"], NOW);
    assert_eq!(printed["date"], "2999-01-01");
    assert_eq!(printed["time_zone"], "UTC");
    assert_eq!(printed["headline"], "");
    assert_eq!(printed["body"], "");
    assert_eq!(printed["health_why"], Value::Null);
    assert_eq!(printed["corrects"], Value::Null);
    for absent in [
        "id",
        "author",
        "corrected_by",
        "corrected",
        "edited",
        "deleted",
    ] {
        assert!(printed.get(absent).is_none(), "{absent} is not in a draft");
    }
}

#[test]
fn the_same_copy_period_and_options_print_the_same_bytes() {
    let repo = Repo::new("status-draft-bytes");
    repo.create("feature", "One", &[]);
    repo.create("question", "Two?", &[]);

    let first = repo.nxs(&WHOLE);
    let second = repo.nxs(&WHOLE);
    let mut md: Vec<&str> = WHOLE.to_vec();
    md.push("--md");
    let first_md = repo.nxs(&md);
    let second_md = repo.nxs(&md);

    assert_eq!(first.code, 0, "{}", stdout(&first));
    assert_eq!(first.stdout, second.stdout);
    assert_eq!(first_md.code, 0, "{}", stdout(&first_md));
    assert_eq!(first_md.stdout, second_md.stdout);
    assert_eq!(repo.draft(whole()), repo.draft(whole()));
}

#[test]
fn the_period_is_a_day_before_now_by_default_and_the_day_counted_in_the_zone() {
    let repo = Repo::new("status-draft-period");

    let printed = repo.ok(&[
        "status",
        "draft",
        "--now",
        "2026-12-08T06:00:00Z",
        "--time-zone",
        "Etc/UTC",
    ]);
    let dated = repo.ok(&[
        "status",
        "draft",
        "--now",
        "2026-12-08T06:00:00Z",
        "--time-zone",
        "UTC",
        "--date",
        "2026-12-07",
    ]);
    let berlin = repo.ok(&[
        "status",
        "draft",
        "--now",
        "2026-12-07T23:30:00Z",
        "--time-zone",
        "Europe/Berlin",
    ]);
    let engine = repo.draft(DraftOptions {
        now: Some("2026-12-08T06:00:00Z".to_owned()),
        time_zone: Some("Etc/UTC".to_owned()),
        ..DraftOptions::default()
    });

    assert_eq!(printed["since"], "2026-12-07T06:00:00Z");
    assert_eq!(printed["until"], "2026-12-08T06:00:00Z");
    assert_eq!(printed["date"], "2026-12-08");
    assert_eq!(printed["time_zone"], "Etc/UTC");
    assert_eq!(dated["date"], "2026-12-07");
    assert_eq!(
        berlin["date"], "2026-12-08",
        "23:30 UTC is past midnight in Berlin"
    );
    assert_eq!(berlin["time_zone"], "Europe/Berlin");
    assert_eq!(engine.since, "2026-12-07T06:00:00Z");
    assert_eq!(engine.date, "2026-12-08");
}

#[test]
fn a_bad_option_is_refused_naming_it() {
    let repo = Repo::new("status-draft-refused");

    let zone = repo.nxs(&["status", "draft", "--time-zone", "Mars/Olympus"]);
    let since = repo.nxs(&["status", "draft", "--since", "yesterday"]);
    let date = repo.nxs(&[
        "status",
        "draft",
        "--time-zone",
        "UTC",
        "--date",
        "2026-13-01",
    ]);
    let after = repo.nxs(&[
        "status",
        "draft",
        "--time-zone",
        "UTC",
        "--now",
        "2026-12-08T06:00:00Z",
        "--since",
        "2026-12-09T00:00:00Z",
    ]);

    for (out, word) in [
        (&zone, "Mars/Olympus"),
        (&since, "yesterday"),
        (&date, "2026-13-01"),
        (&after, "2026-12-09T00:00:00Z"),
    ] {
        assert_eq!(out.code, 1, "{}", stdout(out));
        let error = &json(out)["error"];
        assert_eq!(error["kind"], "validation");
        assert!(error["msg"].as_str().unwrap().contains(word), "{error}");
    }
}

#[test]
fn the_health_is_computed_from_the_goals_in_focus_or_says_why_there_is_none() {
    let repo = Repo::new("status-draft-health");
    let alone = repo.ok(&WHOLE);
    repo.ok(&["space", "create-coordination", "--name", "app"]);
    let unfocused = repo.ok(&WHOLE);
    let goal = repo.ok(&["goal", "add", "--title", "First", "--focus"]);
    let goal_key = goal["key"].as_str().unwrap();
    let ticket = repo.create("feature", "For the goal", &[]);
    repo.ok(&["ticket", "ref", &ticket, "--serves", goal_key]);

    let printed = repo.ok(&WHOLE);
    let draft = repo.draft(whole());

    assert_eq!(alone["health"], Value::Null);
    assert_eq!(alone["health_basis"], "no_coordination_space");
    assert_eq!(alone["goals"], serde_json::json!([]));
    assert_eq!(unfocused["health_basis"], "no_goal_in_focus");
    // Ready work for a goal in focus that nothing moved: at risk.
    assert_eq!(printed["health"], "at_risk");
    assert_eq!(printed["health_computed"], "at_risk");
    assert_eq!(printed["health_basis"], Value::Null);
    let goals = printed["goals"].as_array().unwrap();
    assert_eq!(goals.len(), 1);
    assert_eq!(goals[0]["goal"]["id"], goal["id"]);
    assert_eq!(goals[0]["goal"]["label"], format!("{goal_key} First"));
    assert_eq!(goals[0]["position"], 1);
    assert_eq!(goals[0]["verdict"], "at_risk");
    assert_eq!(goals[0]["counts"]["open"], 1);
    assert_eq!(goals[0]["counts"]["ready"], 1);
    assert_eq!(draft.goals.len(), 1);
    assert_eq!(draft.goals[0].label, format!("{goal_key} First"));
    assert_eq!(draft.health_computed, draft.health);
}

#[test]
fn the_template_is_named_with_whether_it_exists() {
    let repo = Repo::new("status-draft-template");
    // `nxs init` installs the shipped template; without it, the draft says it is missing.
    let path = repo.base.join("repo/factory/status-note.md");
    let _ = fs::remove_file(&path);
    let missing = repo.ok(&WHOLE);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "# The note\n").unwrap();

    let present = repo.ok(&WHOLE);

    assert_eq!(
        missing["template"],
        serde_json::json!({ "path": "factory/status-note.md", "exists": false })
    );
    assert_eq!(
        present["template"],
        serde_json::json!({ "path": "factory/status-note.md", "exists": true })
    );
    assert!(repo.draft(whole()).template.exists);
}

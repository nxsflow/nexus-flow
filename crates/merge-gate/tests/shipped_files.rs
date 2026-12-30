//! NXS-174: the merge gate's files nexus-flow ships under `templates/factory/merge-gate/`, as RFC
//! 0010, "The minimal set nexus-flow ships" and "The workflow", describe them: `gate.toml`,
//! `verdict.schema.json`, `prompt.md` and `github-workflow.yml`.

use std::fs;
use std::path::{Path, PathBuf};

use nexus_flow_merge_gate::gate_toml::{read_gate_toml, Effect, GateTomlError};
use serde_json::{json, Value};
use serde_yaml::Value as Yaml;

/// The merge gate's files in nexus-flow's source tree.
fn shipped(file: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../templates/factory/merge-gate")
        .join(file)
}

fn read(file: &str) -> String {
    fs::read_to_string(shipped(file)).unwrap_or_else(|e| panic!("{file}: {e}"))
}

// --- gate.toml -----------------------------------------------------------------------------------

#[test]
fn the_shipped_gate_toml_leaves_owners_and_verdict_authors_for_the_team() {
    let errors = read_gate_toml(Some(&read("gate.toml"))).expect_err("empty lists");
    assert_eq!(
        errors,
        vec![
            GateTomlError::OwnersEmpty,
            GateTomlError::VerdictAuthorsEmpty
        ],
        "the lists are empty until the team fills them in, and nothing else is wrong"
    );
}

#[test]
fn the_shipped_gate_toml_once_filled_in_defaults_to_owner_with_one_pm_rule() {
    let text = read("gate.toml")
        .replace("owners = []", "owners = [\"owner\"]")
        .replace("verdict_authors = []", "verdict_authors = [\"agent\"]");

    let gate = read_gate_toml(Some(&text)).expect("readable once the lists are filled in");

    assert_eq!(gate.default, Effect::Owner);
    assert_eq!(gate.owners, ["owner"]);
    assert_eq!(gate.verdict_authors, ["agent"]);
    assert_eq!(gate.rules.len(), 1, "{:?}", gate.rules);
    let rule = &gate.rules[0];
    assert_eq!(rule.id, "decided-design");
    assert_eq!(rule.effect, Effect::Pm);
    assert_eq!(
        rule.text.split_whitespace().collect::<Vec<_>>().join(" "),
        "The pull request only carries out decisions the owner has already made and departs \
         from none of them."
    );
}

// --- verdict.schema.json -------------------------------------------------------------------------

/// Whether `verdict` fits the shipped schema.
fn fits(verdict: &Value) -> bool {
    let schema: Value = serde_json::from_str(&read("verdict.schema.json")).unwrap();
    let mut schemas = boon::Schemas::new();
    let mut compiler = boon::Compiler::new();
    compiler.set_default_draft(boon::Draft::V2020_12);
    compiler
        .add_resource("file:///verdict.schema.json", schema)
        .unwrap();
    let index = compiler
        .compile("file:///verdict.schema.json", &mut schemas)
        .unwrap_or_else(|e| panic!("the schema compiles: {e:#}"));
    schemas.validate(verdict, index).is_ok()
}

/// The example verdict of RFC 0010, "The verdict", as the RFC writes it.
fn rfc_example() -> Value {
    json!({
      "format": 1,
      "base": "4f1c2e…",
      "head": "9a07bd…",
      "verdicts": [
        { "rule": "genesis.1", "outcome": "decided", "reason": "Adds `nxs merge-gate rules` exactly as RFC 0010 names it.",
          "decision": { "path": "docs/rfc/0010-merge-gate.md", "section": "nxs merge-gate rules" } },
        { "rule": "genesis.2", "outcome": "not_concerned", "reason": "No stored format changes." },
        { "rule": "decided-design", "outcome": "met", "reason": "Only implements RFC 0010's sections …" }
      ]
    })
}

fn entry<'a>(verdict: &'a mut Value, rule: &str) -> &'a mut Value {
    verdict["verdicts"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["rule"] == rule)
        .unwrap()
}

#[test]
fn the_schema_declares_draft_2020_12() {
    let schema: Value = serde_json::from_str(&read("verdict.schema.json")).unwrap();
    assert_eq!(
        schema["$schema"],
        "https://json-schema.org/draft/2020-12/schema"
    );
}

#[test]
fn the_schema_validates_the_rfcs_example_verdict() {
    assert!(fits(&rfc_example()));
}

#[test]
fn the_schema_accepts_every_outcome_of_either_effect() {
    for outcome in ["not_concerned", "applies", "unsure", "met", "not_met"] {
        let mut v = rfc_example();
        entry(&mut v, "genesis.2")["outcome"] = json!(outcome);
        assert!(fits(&v), "{outcome}");
    }
}

#[test]
fn the_schema_accepts_a_decision_without_a_section() {
    let mut v = rfc_example();
    entry(&mut v, "genesis.1")["decision"] = json!({ "path": "docs/rfc/0010-merge-gate.md" });
    assert!(fits(&v));
}

#[test]
fn the_schema_ignores_unknown_fields() {
    let mut v = rfc_example();
    v["note"] = json!("for people");
    entry(&mut v, "genesis.2")["confidence"] = json!(0.9);
    assert!(fits(&v));
}

#[test]
fn the_schema_rejects_a_verdict_that_is_not_an_object() {
    assert!(!fits(&json!([])));
    assert!(!fits(&json!("verdict")));
}

#[test]
fn the_schema_rejects_a_format_other_than_1() {
    for format in [json!(2), json!(0), json!("1"), json!(1.5)] {
        let mut v = rfc_example();
        v["format"] = format.clone();
        assert!(!fits(&v), "{format}");
    }
    let mut v = rfc_example();
    v.as_object_mut().unwrap().remove("format");
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_a_missing_or_empty_base_or_head() {
    for key in ["base", "head"] {
        let mut v = rfc_example();
        v.as_object_mut().unwrap().remove(key);
        assert!(!fits(&v), "no {key}");
        let mut v = rfc_example();
        v[key] = json!("");
        assert!(!fits(&v), "empty {key}");
        let mut v = rfc_example();
        v[key] = json!(4);
        assert!(!fits(&v), "{key} not a string");
    }
}

#[test]
fn the_schema_rejects_missing_verdicts() {
    let mut v = rfc_example();
    v.as_object_mut().unwrap().remove("verdicts");
    assert!(!fits(&v));
    let mut v = rfc_example();
    v["verdicts"] = json!({});
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_an_entry_without_a_rule_id() {
    let mut v = rfc_example();
    entry(&mut v, "genesis.2")
        .as_object_mut()
        .unwrap()
        .remove("rule");
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_an_id_no_rule_can_have() {
    for id in ["", "Genesis.1", "genesis.0", "genesis.x", "1st", "a.b"] {
        let mut v = rfc_example();
        entry(&mut v, "genesis.2")["rule"] = json!(id);
        assert!(!fits(&v), "{id:?}");
    }
}

#[test]
fn the_schema_rejects_an_unknown_or_missing_outcome() {
    let mut v = rfc_example();
    entry(&mut v, "genesis.2")["outcome"] = json!("maybe");
    assert!(!fits(&v));
    let mut v = rfc_example();
    entry(&mut v, "genesis.2")
        .as_object_mut()
        .unwrap()
        .remove("outcome");
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_an_empty_or_missing_reason() {
    for reason in [json!(""), json!("   \n"), json!(null), json!(3)] {
        let mut v = rfc_example();
        entry(&mut v, "genesis.2")["reason"] = reason.clone();
        assert!(!fits(&v), "{reason}");
    }
    let mut v = rfc_example();
    entry(&mut v, "genesis.2")
        .as_object_mut()
        .unwrap()
        .remove("reason");
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_decided_without_a_decision() {
    let mut v = rfc_example();
    entry(&mut v, "genesis.1")
        .as_object_mut()
        .unwrap()
        .remove("decision");
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_a_decision_for_another_outcome() {
    let mut v = rfc_example();
    entry(&mut v, "genesis.2")["decision"] = json!({ "path": "docs/rfc/0010-merge-gate.md" });
    assert!(!fits(&v));
}

#[test]
fn the_schema_rejects_a_decision_without_a_plain_path() {
    for decision in [
        json!({}),
        json!({ "path": "" }),
        json!({ "path": "/etc/passwd" }),
        json!({ "path": 7 }),
        json!({ "path": "docs/rfc/0010-merge-gate.md", "section": 7 }),
        json!("docs/rfc/0010-merge-gate.md"),
    ] {
        let mut v = rfc_example();
        entry(&mut v, "genesis.1")["decision"] = decision.clone();
        assert!(!fits(&v), "{decision}");
    }
}

// --- prompt.md -----------------------------------------------------------------------------------

#[test]
fn the_prompt_asks_for_what_the_rfc_names() {
    let prompt = read("prompt.md");
    for words in [
        // The schema is the factory space's part `merge-gate-schema` (RFC 0013).
        "merge-gate-schema",
        "nxs merge-gate rules",
        "`unsure`",
        "`decided`",
        "`applies`",
        "`met`",
        "`not_met`",
        "`not_concerned`",
        "`decision`",
        "<!-- nexus-flow: merge-gate-verdict -->",
    ] {
        assert!(prompt.contains(words), "prompt.md names {words}");
    }
}

// --- github-workflow.yml -------------------------------------------------------------------------

fn workflow() -> Yaml {
    serde_yaml::from_str(&read("github-workflow.yml")).expect("the workflow is YAML")
}

/// The workflow's single job.
fn job(workflow: &Yaml) -> &Yaml {
    let jobs = workflow["jobs"].as_mapping().expect("jobs");
    assert_eq!(jobs.len(), 1, "one job");
    jobs.values().next().unwrap()
}

/// Every `run:` script of the job, joined.
fn scripts(job: &Yaml) -> String {
    job["steps"]
        .as_sequence()
        .expect("steps")
        .iter()
        .filter_map(|s| s["run"].as_str())
        .collect::<Vec<_>>()
        .join("\n")
}

fn types(workflow: &Yaml, event: &str) -> Vec<String> {
    workflow["on"][event]["types"]
        .as_sequence()
        .unwrap_or_else(|| panic!("{event} has types"))
        .iter()
        .map(|t| t.as_str().unwrap().to_string())
        .collect()
}

#[test]
fn the_workflow_runs_on_the_three_events_the_rfc_names_and_no_other() {
    let w = workflow();
    let events: Vec<&str> = w["on"]
        .as_mapping()
        .expect("on")
        .keys()
        .map(|k| k.as_str().unwrap())
        .collect();
    assert_eq!(
        events,
        [
            "pull_request_target",
            "issue_comment",
            "pull_request_review"
        ]
    );
    assert_eq!(
        types(&w, "pull_request_target"),
        ["opened", "reopened", "ready_for_review", "synchronize"]
    );
    assert_eq!(types(&w, "issue_comment"), ["created"]);
    assert_eq!(types(&w, "pull_request_review"), ["submitted", "dismissed"]);
}

#[test]
fn the_workflow_reacts_to_a_comment_only_on_a_pull_request_with_the_verdict_mark() {
    let w = workflow();
    let condition = job(&w)["if"].as_str().expect("the job has a condition");
    assert!(condition.contains("github.event.issue.pull_request"));
    assert!(condition.contains("<!-- nexus-flow: merge-gate-verdict -->"));
}

#[test]
fn the_workflow_skips_drafts() {
    let w = workflow();
    let condition = job(&w)["if"].as_str().unwrap();
    assert!(condition.contains("github.event.pull_request.draft"));
    // A comment's event carries no draft flag: the workflow asks the forge.
    assert!(scripts(job(&w)).contains(".draft"));
}

#[test]
fn the_workflow_checks_out_the_base_and_never_the_head() {
    let w = workflow();
    let job = job(&w);
    let checkout = job["steps"]
        .as_sequence()
        .unwrap()
        .iter()
        .find(|s| {
            s["uses"]
                .as_str()
                .is_some_and(|u| u.starts_with("actions/checkout@"))
        })
        .expect("a checkout step");
    assert_eq!(checkout["with"]["ref"].as_str(), Some("${{ env.BASE }}"));
    let run = scripts(job);
    assert!(run.contains("git fetch"), "the head's commits are fetched");
    assert!(
        !run.contains("git checkout") && !run.contains("git switch"),
        "the head is never checked out"
    );
}

#[test]
fn the_workflow_pins_nxs_with_a_checksum() {
    let w = workflow();
    let job = job(&w);
    let env = &job["env"];
    assert!(env["NXS_VERSION"].is_string(), "the version is pinned");
    assert!(env["NXS_SHA256"].is_string(), "its checksum is pinned");
    let run = scripts(job);
    assert!(run.contains("$NXS_VERSION"));
    assert!(run.contains("sha256sum -c"));
}

#[test]
fn the_workflow_decides_with_nxs_and_posts_merge_gate() {
    let w = workflow();
    let run = scripts(job(&w));
    assert!(run.contains(
        "merge-gate decide --base \"$BASE\" --head \"$HEAD\" --comments comments.json --reviews reviews.json"
    ));
    assert!(run.contains("statuses/$HEAD"));
    assert!(run.contains("context=merge-gate"));
    assert!(run.contains("GITHUB_STEP_SUMMARY"));
}

#[test]
fn the_workflow_needs_no_secret_and_writes_only_statuses() {
    let text = read("github-workflow.yml");
    assert!(
        !text.contains("secrets."),
        "no secret beyond the run's token"
    );
    let w = workflow();
    let permissions = w["permissions"].as_mapping().expect("permissions");
    for (scope, access) in permissions {
        let (scope, access) = (scope.as_str().unwrap(), access.as_str().unwrap());
        if scope == "statuses" {
            assert_eq!(access, "write");
        } else {
            assert_eq!(access, "read", "{scope}");
        }
    }
}

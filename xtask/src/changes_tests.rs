use std::fs;
use std::path::Path;

use super::*;

const FEATURE: &str = "---
type: feature
tickets: [NXS-1]
---
A thing.

## Problem
There was no thing.

## Use
Run the thing.
";

fn with_facade(verdict: &str) -> String {
    FEATURE.replace(
        "tickets: [NXS-1]",
        &format!("tickets: [NXS-1]\nfacade: {verdict}"),
    )
}

fn git(root: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args(args)
        .current_dir(root)
        .env("GIT_AUTHOR_NAME", "t")
        .env("GIT_AUTHOR_EMAIL", "t@t")
        .env("GIT_COMMITTER_NAME", "t")
        .env("GIT_COMMITTER_EMAIL", "t@t")
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

fn init_repo() -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    git(root, &["init", "-q", "-b", "main"]);
    fs::write(root.join("README"), "base\n").unwrap();
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", "base"]);
    dir
}

fn write_at(root: &Path, rel: &str, text: &str) {
    let path = root.join(rel);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn commit_all(root: &Path, msg: &str) {
    git(root, &["add", "-A"]);
    git(root, &["commit", "-qm", msg]);
}

/// A PR on its own branch that writes each `(path, text)`.
fn pr(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = init_repo();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    for (rel, text) in files {
        write_at(root, rel, text);
    }
    commit_all(root, "pr");
    dir
}

/// A PR that touches exactly `paths` and carries no fragment.
fn pr_touching(paths: &[&str]) -> tempfile::TempDir {
    let files: Vec<(&str, &str)> = paths.iter().map(|p| (*p, "changed\n")).collect();
    pr(&files)
}

fn no_labels() -> Vec<String> {
    Vec::new()
}

fn run(root: &Path) -> Result<()> {
    check(root, "main", &no_labels())
}

// ---- the new-fragment rule ----

#[test]
fn a_product_change_with_a_new_fragment_passes() {
    let dir = pr(&[
        ("crates/core/src/lib.rs", "// code\n"),
        ("changes/x.md", FEATURE),
    ]);
    run(dir.path()).unwrap();
}

#[test]
fn a_product_change_without_a_fragment_fails_and_names_the_label() {
    let dir = pr_touching(&["crates/core/src/lib.rs"]);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("crates/core/src/lib.rs"), "{e}");
    assert!(e.contains(SKIP_LABEL), "{e}");
}

#[test]
fn editing_an_existing_fragment_is_not_a_new_fragment() {
    let dir = init_repo();
    let root = dir.path();
    write_at(root, "changes/old.md", FEATURE);
    commit_all(root, "base fragment");
    git(root, &["checkout", "-q", "-b", "feature"]);
    write_at(root, "crates/core/src/lib.rs", "// code\n");
    write_at(
        root,
        "changes/old.md",
        &FEATURE.replace("A thing.", "A better thing."),
    );
    commit_all(root, "edit the old fragment");
    let e = run(root).unwrap_err().to_string();
    assert!(e.contains("new fragment"), "{e}");
}

#[test]
fn the_readme_is_not_a_fragment() {
    let dir = pr(&[
        ("crates/core/src/lib.rs", "// code\n"),
        ("changes/README.md", "# docs\n"),
    ]);
    assert!(run(dir.path()).is_err());
}

#[test]
fn the_label_waives_the_fragment() {
    let dir = pr_touching(&["crates/core/src/lib.rs"]);
    check(dir.path(), "main", &["ci".into(), SKIP_LABEL.into()]).unwrap();
}

#[test]
fn the_label_is_skip_changes() {
    assert_eq!(SKIP_LABEL, "skip-changes");
}

#[test]
fn another_label_waives_nothing() {
    let dir = pr_touching(&["crates/core/src/lib.rs"]);
    assert!(check(dir.path(), "main", &["skip-changelog".into(), "ci".into()]).is_err());
}

#[test]
fn an_empty_diff_fails() {
    let dir = init_repo();
    let root = dir.path();
    git(root, &["checkout", "-q", "-b", "feature"]);
    git(root, &["commit", "-q", "--allow-empty", "-m", "empty"]);
    let e = run(root).unwrap_err().to_string();
    assert!(e.contains("empty"), "{e}");
}

#[test]
fn every_path_is_judged_not_only_the_first() {
    let dir = pr_touching(&["docs/specs/a.md", "install.sh"]);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("install.sh"), "{e}");
}

#[test]
fn the_named_paths_are_capped() {
    let paths: Vec<String> = (0..13)
        .map(|i| format!("crates/core/src/m{i:02}.rs"))
        .collect();
    let refs: Vec<&str> = paths.iter().map(String::as_str).collect();
    let dir = pr_touching(&refs);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("and 3 more"), "{e}");
    assert!(!e.contains("m12.rs"), "{e}");
}

#[test]
fn a_deletion_of_shipping_code_needs_a_fragment() {
    let dir = init_repo();
    let root = dir.path();
    write_at(root, "crates/core/src/old.rs", "fn f() {}\n");
    commit_all(root, "base");
    git(root, &["checkout", "-q", "-b", "feature"]);
    fs::remove_file(root.join("crates/core/src/old.rs")).unwrap();
    write_at(root, "docs/specs/x.md", "why\n");
    commit_all(root, "delete");
    let e = run(root).unwrap_err().to_string();
    assert!(e.contains("crates/core/src/old.rs"), "{e}");
}

#[test]
fn a_move_out_of_the_product_into_an_exempt_dir_needs_a_fragment() {
    let dir = init_repo();
    let root = dir.path();
    write_at(root, "crates/core/src/gone.rs", "fn f() {}\n");
    commit_all(root, "base");
    git(root, &["checkout", "-q", "-b", "feature"]);
    fs::create_dir_all(root.join("docs/specs")).unwrap();
    git(
        root,
        &["mv", "crates/core/src/gone.rs", "docs/specs/gone.rs"],
    );
    git(root, &["commit", "-qm", "move"]);
    let e = run(root).unwrap_err().to_string();
    assert!(e.contains("crates/core/src/gone.rs"), "{e}");
}

// ---- the allowlist ----

#[test]
fn docs_factory_tests_and_ci_need_no_fragment() {
    for paths in [
        &["docs/specs/release-management.md"][..],
        &["factory/FACTORY.md", "factory/decisions/2026-12-07-x.md"],
        &[".github/workflows/ci.yml"],
        &["xtask/src/runners.rs", "tests/install.sh.test.sh"],
        &["crates/core/tests/graph.rs"],
        &["README.md", "CONTRIBUTING.md", "AGENTS.md"],
        &[
            "npm/mcp/test/verify.test.js",
            "agent-sidecar/test/x.test.ts",
        ],
        &["content/test/docs.test.mjs"],
        &["examples/tauri-board/src/main.rs"],
        &["CLAUDE.md", "NEXUS_MEMORY.md"],
        &["changes/README.md"],
        &[".claude/settings.json", ".gitignore", ".envrc"],
    ] {
        let dir = pr_touching(paths);
        run(dir.path()).unwrap_or_else(|e| panic!("{paths:?}: {e}"));
    }
}

#[test]
fn what_ships_needs_a_fragment() {
    for shipping in [
        "crates/core/src/lib.rs",
        "crates/cli/docs/guide/core-concepts.md",
        "crates/nxs/docs/develop/index.md",
        "docs/architecture/overview.svg",
        "docs/generated/commands.json",
        "npm/mcp/lib/verify.js",
        "agent-sidecar/src/index.ts",
        "install.sh",
        "Cargo.toml",
        "Cargo.lock",
        "LICENSE",
        "content/data/x.json",
        ".github/workflows/release.yml",
        ".github/workflows/promote.yml",
        ".github/workflows/publish-content.yml",
        ".github/scripts/publish-release.sh",
        ".github/scripts/require-green-ci.sh",
        // The gate's own definition: moving the boundary takes a fragment or the label.
        ".github/workflows/pr-checks.yml",
        "xtask/src/changes.rs",
        "xtask/src/fragments.rs",
        "xtask/src/facade.rs",
        "release/platforms",
        "release-notes.json",
        ".cargo/config.toml",
    ] {
        let dir = pr_touching(&[shipping]);
        let e = run(dir.path()).expect_err(shipping).to_string();
        assert!(e.contains(shipping), "{shipping}: {e}");
    }
}

#[test]
fn one_shipping_path_among_exempt_ones_is_named_alone() {
    let dir = pr_touching(&["docs/specs/x.md", "crates/core/src/lib.rs"]);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("crates/core/src/lib.rs"), "{e}");
    assert!(!e.contains("docs/specs/x.md"), "{e}");
}

#[test]
fn the_tests_of_a_consumed_surface_are_not_exempt() {
    for path in [
        "crates/facade/tests/validate.rs",
        "crates/chat/tests/send.rs",
        "crates/memory/tests/recall.rs",
        "crates/foundation/tests/store.rs",
    ] {
        let dir = pr_touching(&[path]);
        let e = run(dir.path()).expect_err(path).to_string();
        assert!(e.contains(path), "{path}: {e}");
    }
}

#[test]
fn the_allowlist_is_segment_exact() {
    assert!(has_no_product_impact("docs/specs/a.md"));
    assert!(has_no_product_impact("factory/roles/pm.md"));
    assert!(!has_no_product_impact("factory"));
    assert!(!has_no_product_impact("factory-x/a.md"));
    assert!(!has_no_product_impact("docs-site/a.md"));
    assert!(!has_no_product_impact("README.md.bak"));
    assert!(!has_no_product_impact("crates/core/testsuite/a.rs"));
    assert!(!has_no_product_impact("crates/core/tests"));
    assert!(!has_no_product_impact("xtask"));
}

/// Whether a workflow file can publish: it holds a write scope that reaches outside the run, or
/// other workflows can call it.
fn can_publish(workflow: &str) -> bool {
    workflow.lines().map(str::trim_start).any(|l| {
        l.starts_with("workflow_call:")
            || ["contents:", "id-token:", "packages:"].iter().any(|scope| {
                l.strip_prefix(scope)
                    .is_some_and(|rest| rest.trim_start().starts_with("write"))
            })
    })
}

#[test]
fn every_publishing_workflow_is_carved_out() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows");
    let mut publishing = Vec::new();
    for entry in fs::read_dir(&dir).unwrap() {
        let path = entry.unwrap().path();
        if path.extension().and_then(|e| e.to_str()) != Some("yml") {
            continue;
        }
        let rel = format!(
            ".github/workflows/{}",
            path.file_name().unwrap().to_str().unwrap()
        );
        if can_publish(&fs::read_to_string(&path).unwrap()) {
            assert!(
                !has_no_product_impact(&rel),
                "{rel} can publish but is exempt from the changes check — name it in \
                 SHIPS_THOUGH_BELOW_AN_EXEMPT_DIR"
            );
            publishing.push(rel);
        }
    }
    assert!(
        publishing.contains(&".github/workflows/release.yml".to_string()),
        "{publishing:?}"
    );
}

#[test]
fn can_publish_reads_the_scopes_that_reach_outside_the_run() {
    assert!(can_publish("permissions:\n  id-token: write # oidc\n"));
    assert!(can_publish("    contents:   write\n"));
    assert!(can_publish("on:\n  workflow_call:\n"));
    assert!(!can_publish(
        "permissions:\n  contents: read\n  actions: read\n"
    ));
    assert!(!can_publish("# contents: write in a comment\n"));
}

#[test]
fn the_workflow_names_the_label_of_this_module_and_no_other() {
    let wf = fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/pr-checks.yml"),
    )
    .unwrap();
    assert!(
        wf.contains(&format!("'{SKIP_LABEL}'")),
        "pr-checks.yml must name {SKIP_LABEL}"
    );
    assert!(
        !wf.contains("skip-changelog"),
        "pr-checks.yml still names skip-changelog"
    );
    assert!(wf.contains("cargo xtask changes check"), "{wf}");
    let old =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/changelog-check.yml");
    assert!(
        !old.exists(),
        "changelog-check.yml is replaced by the changes check in pr-checks.yml"
    );
}

// ---- the schema in the gate ----

#[test]
fn a_malformed_fragment_anywhere_in_changes_fails() {
    let dir = init_repo();
    let root = dir.path();
    write_at(
        root,
        "changes/old.md",
        "---\ntype: added\n---\n[en]\nx\n[de]\ny\n",
    );
    commit_all(root, "an old-format fragment on the base");
    git(root, &["checkout", "-q", "-b", "feature"]);
    write_at(root, "crates/core/src/lib.rs", "// code\n");
    write_at(root, "changes/x.md", FEATURE);
    commit_all(root, "pr");
    let e = format!("{:#}", run(root).unwrap_err());
    assert!(e.contains("changes/old.md"), "{e}");
}

#[test]
fn the_label_does_not_waive_the_schema() {
    let dir = pr(&[
        ("crates/core/src/lib.rs", "// code\n"),
        ("changes/bad.md", "garbage"),
    ]);
    assert!(check(dir.path(), "main", &[SKIP_LABEL.into()]).is_err());
}

#[test]
fn validate_checks_every_fragment_and_skips_the_readme() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    validate(root).unwrap();
    write_at(root, "changes/README.md", "# Fragments\n");
    write_at(root, "changes/good.md", FEATURE);
    assert_eq!(validate(root).unwrap(), 1);
    write_at(root, "changes/bad.md", "no frontmatter");
    let e = format!("{:#}", validate(root).unwrap_err());
    assert!(e.contains("changes/bad.md"), "{e}");
}

// ---- the facade verdict ----

/// A PR that changes behaviour behind unchanged signatures in the consumed surfaces, with
/// `fragments` as `(name, body)`.
fn behavioural_break_pr(fragments: &[(&str, &str)]) -> tempfile::TempDir {
    let mut files = vec![
        (
            "crates/facade/src/validate.rs".to_string(),
            "pub fn author() {}\n".to_string(),
        ),
        (
            "crates/memory/src/facade.rs".to_string(),
            "// delegates\n".to_string(),
        ),
        (
            "crates/chat/src/facade.rs".to_string(),
            "// delegates\n".to_string(),
        ),
    ];
    for (name, body) in fragments {
        files.push((format!("changes/{name}"), body.to_string()));
    }
    let refs: Vec<(&str, &str)> = files
        .iter()
        .map(|(p, t)| (p.as_str(), t.as_str()))
        .collect();
    pr(&refs)
}

#[test]
fn a_consumed_surface_without_a_verdict_fails() {
    let dir = behavioural_break_pr(&[("actor.md", FEATURE)]);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("facade:"), "{e}");
    assert!(e.contains("changes/actor.md"), "{e}");
    assert!(e.contains("crates/facade/src/validate.rs"), "{e}");
}

#[test]
fn any_explicit_verdict_satisfies_it() {
    for verdict in ["none", "changed", "breaking"] {
        let dir = behavioural_break_pr(&[("actor.md", &with_facade(verdict))]);
        run(dir.path()).unwrap_or_else(|e| panic!("{verdict}: {e}"));
    }
}

#[test]
fn every_fragment_the_pr_touches_needs_the_verdict() {
    let marked = with_facade("none");
    let dir = behavioural_break_pr(&[("marked.md", &marked), ("silent.md", FEATURE)]);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("changes/silent.md"), "{e}");
}

#[test]
fn the_contract_critical_crate_asks_for_the_verdict() {
    let dir = pr(&[
        (
            "crates/foundation/src/model.rs",
            "pub fn validate_author() {}\n",
        ),
        ("changes/actor.md", FEATURE),
    ]);
    let e = run(dir.path()).unwrap_err().to_string();
    assert!(e.contains("crates/foundation/src/model.rs"), "{e}");
}

#[test]
fn a_deletion_from_a_consumed_surface_asks_for_the_verdict() {
    let dir = init_repo();
    let root = dir.path();
    write_at(root, "crates/facade/src/legacy.rs", "pub fn gone() {}\n");
    commit_all(root, "base");
    git(root, &["checkout", "-q", "-b", "feature"]);
    fs::remove_file(root.join("crates/facade/src/legacy.rs")).unwrap();
    write_at(root, "changes/cleanup.md", FEATURE);
    commit_all(root, "drop");
    let e = run(root).unwrap_err().to_string();
    assert!(e.contains("crates/facade/src/legacy.rs"), "{e}");
}

#[test]
fn a_move_out_of_a_consumed_surface_asks_for_the_verdict() {
    let dir = init_repo();
    let root = dir.path();
    write_at(root, "crates/memory/src/leaving.rs", "pub fn m() {}\n");
    commit_all(root, "base");
    git(root, &["checkout", "-q", "-b", "feature"]);
    fs::remove_file(root.join("crates/memory/src/leaving.rs")).unwrap();
    write_at(root, "crates/core/src/leaving.rs", "pub fn m() {}\n");
    write_at(root, "changes/move.md", FEATURE);
    commit_all(root, "move");
    let e = run(root).unwrap_err().to_string();
    assert!(e.contains("crates/memory/src/leaving.rs"), "{e}");
}

#[test]
fn no_consumed_surface_asks_for_no_verdict() {
    let dir = pr(&[
        ("crates/core/src/lib.rs", "// internal\n"),
        ("changes/x.md", FEATURE),
    ]);
    run(dir.path()).unwrap();
}

// ---- `version set`: what it checks before it bumps ----

fn workspace(version: &str, fragments: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    write_at(
        root,
        "Cargo.toml",
        &format!("[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{version}\"\n"),
    );
    for (name, body) in fragments {
        write_at(root, &format!("changes/{name}"), body);
    }
    dir
}

#[test]
fn a_release_refuses_a_malformed_fragment() {
    let dir = workspace(
        "0.7.1",
        &[("bad.md", "---\ntype: added\n---\n[en]\nx\n[de]\ny\n")],
    );
    let e = format!("{:#}", before_version_set(dir.path(), "0.8.0").unwrap_err());
    assert!(e.contains("changes/bad.md"), "{e}");
}

#[test]
fn a_patch_bump_refuses_a_facade_break() {
    let dir = workspace("0.7.1", &[("f.md", &with_facade("breaking"))]);
    let e = before_version_set(dir.path(), "0.7.2")
        .unwrap_err()
        .to_string();
    assert!(
        e.contains("facade: breaking") && e.contains("changes/f.md"),
        "{e}"
    );
}

#[test]
fn a_minor_bump_takes_a_facade_break_and_a_patch_bump_takes_the_rest() {
    let dir = workspace("0.7.1", &[("f.md", &with_facade("breaking"))]);
    before_version_set(dir.path(), "0.8.0").unwrap();
    let dir = workspace(
        "0.7.1",
        &[("f.md", &with_facade("changed")), ("g.md", FEATURE)],
    );
    before_version_set(dir.path(), "0.7.2").unwrap();
}

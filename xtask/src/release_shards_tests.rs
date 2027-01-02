use std::collections::BTreeMap;
use std::path::Path;

use super::*;

fn target(package: &str, name: &str, kind: &str) -> Target {
    Target {
        package: package.to_string(),
        name: name.to_string(),
        kind: kind.to_string(),
    }
}

/// A workspace like the real one in small: two libraries, a binary, a build script, a cdylib, and
/// test targets, one name shared by two packages.
fn workspace() -> Vec<Target> {
    let mut t = vec![
        target("store", "nexus_flow_store", "lib"),
        target("nxs", "nxs", "lib"),
        target("nxs", "nxs", "bin"),
        target("facade", "build-script-build", "custom-build"),
        target("browser", "nexus_flow_browser", "cdylib"),
    ];
    for name in ["a", "b", "c", "d", "e", "f", "g", "h"] {
        t.push(target("store", name, "test"));
    }
    for name in ["i", "j", "k", "l", "sync_relay"] {
        t.push(target("nxs", name, "test"));
    }
    t.push(target("store", "sync_relay", "test"));
    t
}

fn covered(shards: &[Shard]) -> BTreeMap<String, usize> {
    let mut seen = BTreeMap::new();
    for shard in shards {
        for command in commands(shard) {
            let mut args = command.iter();
            while let Some(arg) = args.next() {
                if arg == "--test" {
                    *seen.entry(args.next().unwrap().clone()).or_insert(0) += 1;
                }
            }
        }
    }
    seen
}

#[test]
fn every_test_target_runs_once_and_shard_one_carries_the_units_and_the_doctests() {
    let targets = workspace();
    let shards = plan(&targets, 3).unwrap();
    assert_eq!(shards.len(), 3);
    assert_eq!(
        shards.iter().map(|s| s.number).collect::<Vec<_>>(),
        vec![1, 2, 3]
    );
    let seen = covered(&shards);
    assert_eq!(seen.len(), 14, "{seen:?}");
    assert!(seen.values().all(|n| *n == 1), "{seen:?}");
    assert!(shards[0].units && shards[0].doc, "{shards:?}");
    assert!(shards[1..].iter().all(|s| !s.units && !s.doc), "{shards:?}");
    let all: Vec<_> = commands(&shards[0]);
    assert!(all[0].contains(&"--lib".to_string()) && all[0].contains(&"--bins".to_string()));
    assert_eq!(
        all.last().unwrap(),
        &[
            "test",
            "--workspace",
            "--release",
            "--no-fail-fast",
            "--doc"
        ]
        .map(String::from)
        .to_vec(),
        "the doctests run in a command of their own"
    );
    check_plan(&targets, &shards).expect("the plan covers the workspace");
}

#[test]
fn every_command_builds_with_the_feature_set_of_all() {
    let shards = plan(&workspace(), 3).unwrap();
    for shard in &shards {
        for command in commands(shard) {
            assert_eq!(
                command[..4],
                ["test", "--workspace", "--release", "--no-fail-fast"].map(String::from),
                "{command:?}"
            );
            assert!(
                !command.iter().any(|a| a == "-p" || a == "--package"),
                "{command:?}"
            );
        }
    }
}

#[test]
fn the_shards_hold_about_equal_numbers_of_binaries_and_a_shared_name_counts_twice() {
    let targets = workspace();
    let shards = plan(&targets, 3).unwrap();
    // 3 unit binaries (two libraries, nxs's binary; the cdylib has tests too: 4) and 14 names, one
    // of them in two packages: 4 + 15 = 19 binaries.
    let total: usize = shards.iter().map(|s| s.binaries).sum();
    assert_eq!(total, 19, "{shards:?}");
    let sizes: Vec<usize> = shards.iter().map(|s| s.binaries).collect();
    let (min, max) = (sizes.iter().min().unwrap(), sizes.iter().max().unwrap());
    assert!(max - min <= 2, "{sizes:?}");
    let with_shared = shards
        .iter()
        .find(|s| s.tests.iter().any(|t| t == "sync_relay"))
        .unwrap();
    let names = with_shared.tests.len() + if with_shared.units { 4 } else { 0 };
    assert_eq!(
        with_shared.binaries,
        names + 1,
        "sync_relay counts as two binaries: {with_shared:?}"
    );
}

#[test]
fn a_target_kind_the_plan_does_not_know_fails_closed() {
    let mut targets = workspace();
    targets.push(target("nxs", "demo", "example"));
    let err = plan(&targets, 3).unwrap_err().to_string();
    assert!(err.contains("example") && err.contains("demo"), "{err}");
    let mut targets = workspace();
    targets.push(target("store", "speed", "bench"));
    assert!(plan(&targets, 3).is_err());
}

#[test]
fn the_check_fails_when_a_test_target_is_in_no_shard_or_in_two() {
    let targets = workspace();
    let mut shards = plan(&targets, 3).unwrap();
    let dropped = shards[2].tests.pop().unwrap();
    let err = check_plan(&targets, &shards).unwrap_err().to_string();
    assert!(err.contains(&dropped), "{err}");

    let mut shards = plan(&targets, 3).unwrap();
    let twice = shards[1].tests[0].clone();
    shards[2].tests.push(twice.clone());
    let err = check_plan(&targets, &shards).unwrap_err().to_string();
    assert!(err.contains(&twice), "{err}");

    let mut shards = plan(&targets, 3).unwrap();
    shards[0].doc = false;
    let err = check_plan(&targets, &shards).unwrap_err().to_string();
    assert!(err.contains("doctests"), "{err}");

    let mut shards = plan(&targets, 3).unwrap();
    shards[1].units = true;
    let err = check_plan(&targets, &shards).unwrap_err().to_string();
    assert!(err.contains("--lib --bins"), "{err}");
}

fn ci(matrix: &str, fail_fast: &str, run: &str, extra: &str) -> String {
    format!(
        "jobs:
  tests-debug:
    steps:
      - run: cargo test --all --no-fail-fast
{extra}  tests-release:
    strategy:
      fail-fast: {fail_fast}
      matrix:
        shard: {matrix}
    steps:
      - uses: actions/checkout@v5
      - name: Tests (release)
        run: {run}
"
    )
}

#[test]
fn the_workflow_check_wants_exactly_the_plan_s_shards_without_fail_fast() {
    let good = ci("[1, 2, 3, 4, 5, 6]", "false", STEP_RUN, "");
    check_workflow(&good).expect("the matrix runs the plan's shards");

    let err = check_workflow(&ci("[1, 2, 3, 4, 5]", "false", STEP_RUN, ""))
        .unwrap_err()
        .to_string();
    assert!(err.contains("matrix"), "{err}");
    let err = check_workflow(&ci("[1, 2, 3, 4, 5, 6, 7]", "false", STEP_RUN, ""))
        .unwrap_err()
        .to_string();
    assert!(err.contains("matrix"), "{err}");
    let err = check_workflow(&ci("[1, 2, 3, 4, 5, 6]", "true", STEP_RUN, ""))
        .unwrap_err()
        .to_string();
    assert!(err.contains("fail-fast"), "{err}");
    let err = check_workflow(&ci(
        "[1, 2, 3, 4, 5, 6]",
        "false",
        "cargo test --all --release",
        "",
    ))
    .unwrap_err()
    .to_string();
    assert!(err.contains(STEP_RUN), "{err}");
}

#[test]
fn the_workflow_check_refuses_another_release_profile_test() {
    let extra = "      - run: cargo test --all --release --no-fail-fast\n";
    let err = check_workflow(&ci("[1, 2, 3, 4, 5, 6]", "false", STEP_RUN, extra))
        .unwrap_err()
        .to_string();
    assert!(err.contains("tests-debug"), "{err}");
}

#[test]
fn the_tree_today_runs_every_test_target_in_the_shards_of_ci_yml() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let covered = check(&root).expect("the shards cover the workspace");
    assert!(covered.contains("6 shards"), "{covered}");
}

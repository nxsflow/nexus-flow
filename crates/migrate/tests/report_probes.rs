//! NXS-189: what the report finds around the workspace that can hold work stored nowhere else
//! (RFC 0008, "What the move reports", "The installed base"): v1's parked work, a second working
//! copy that is not clean, the other sites in the log, the v1 workspaces that have not moved, the
//! v1 binaries on `PATH`, and whether v1's sync service still has the workspace registered.

mod fixture;

use std::path::{Path, PathBuf};
use std::process::Command;

use fixture::{Fixture, Op};
use nexus_flow_migrate::report::probes::{probe, Surroundings};
use nexus_flow_migrate::report::Report;
use nexus_flow_migrate::v1_reader::V1Workspace;

/// The service home, data home and `PATH` of a test: empty folders beside the fixture.
fn around(f: &Fixture) -> (Surroundings, PathBuf) {
    let base = f.root().join("around");
    for dir in ["home", "data", "bin"] {
        std::fs::create_dir_all(base.join(dir)).unwrap();
    }
    let surroundings = Surroundings {
        home: Some(base.join("home")),
        data_home: Some(base.join("data")),
        path: Some(base.join("bin").into_os_string()),
        exe: None,
    };
    (surroundings, base)
}

fn reports(f: &Fixture, around: &Surroundings) -> Vec<Report> {
    let workspace = V1Workspace::open(&f.nxs()).unwrap();
    let ops = workspace.ops().unwrap();
    probe(f.root(), Some(&workspace), &ops, around).unwrap()
}

/// The reports of `kind`.
fn of(reports: &[Report], kind: &str) -> Vec<Report> {
    reports
        .iter()
        .filter(|r| serde_json::to_value(r).unwrap()["kind"] == kind)
        .cloned()
        .collect()
}

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

#[test]
fn parked_work_lists_every_park_not_resumed() {
    let f = Fixture::v1();
    f.sql(
        "CREATE TABLE parked_work(id INTEGER PRIMARY KEY AUTOINCREMENT, scope_key TEXT NOT NULL,
             branch TEXT NOT NULL, commit_id TEXT NOT NULL, base_branch TEXT NOT NULL,
             base_commit TEXT NOT NULL, created_branch INTEGER NOT NULL, committed INTEGER NOT NULL,
             parked_at TEXT NOT NULL, resumed_at TEXT);
         INSERT INTO parked_work(scope_key, branch, commit_id, base_branch, base_commit,
             created_branch, committed, parked_at, resumed_at) VALUES
           ('s', 'nxs/park/b', 'c2', 'main', 'b0', 1, 1, '2025-01-02', NULL),
           ('s', 'nxs/park/a', 'c1', 'main', 'b0', 1, 1, '2025-01-01', NULL),
           ('s', 'nxs/park/done', 'c3', 'main', 'b0', 1, 1, '2025-01-01', '2025-01-03');",
    );
    let (around, _) = around(&f);

    let parked = of(&reports(&f, &around), "parked_work");

    assert_eq!(
        parked,
        [
            Report::ParkedWork {
                branch: "nxs/park/b".to_owned(),
                commit: "c2".to_owned()
            },
            Report::ParkedWork {
                branch: "nxs/park/a".to_owned(),
                commit: "c1".to_owned()
            },
        ]
    );
}

#[test]
fn a_workspace_that_never_parked_has_no_parked_work() {
    let f = Fixture::v1();
    let (around, _) = around(&f);

    assert!(of(&reports(&f, &around), "parked_work").is_empty());
}

#[test]
fn a_second_working_copy_is_named_when_it_is_not_clean() {
    let f = Fixture::v1();
    let (around, _) = around(&f);
    let name = f.root().file_name().unwrap().to_str().unwrap().to_owned();
    let copy = f.root().with_file_name(format!("{name}-v2"));
    let _ = std::fs::remove_dir_all(&copy);
    std::fs::create_dir_all(&copy).unwrap();
    git(&copy, &["init", "-q"]);

    let clean = of(&reports(&f, &around), "second_working_copy");
    std::fs::write(copy.join("work.txt"), "unsaved").unwrap();
    let dirty = of(&reports(&f, &around), "second_working_copy");
    std::fs::remove_dir_all(&copy).unwrap();

    assert!(clean.is_empty(), "a clean copy is not named: {clean:?}");
    assert_eq!(
        dirty,
        [Report::SecondWorkingCopy {
            path: format!("../{name}-v2"),
            clean: false
        }]
    );
}

#[test]
fn other_replicas_lists_each_other_site_with_its_prefix_and_last_op() {
    let f = Fixture::v1();
    let op = |op_id: &'static str, site: i64, target: &'static str, at: &'static str| Op {
        site,
        target_id: target,
        wall_clock: Some(at),
        ..Op::title(op_id, 1, site)
    };
    f.insert(&[
        op("a", 1, "6j6v.aaaa", "2025-01-01T00:00:00Z"),
        op("b", 3, "k2p9.bbbb", "2025-01-03T00:00:00Z"),
        op("c", 3, "k2p9.cccc", "2025-01-05T00:00:00Z"),
        op("d", 2, "7q7q.dddd", "2025-01-04T00:00:00Z"),
    ]);
    let (around, _) = around(&f);

    let others = of(&reports(&f, &around), "other_replicas");

    assert_eq!(
        others,
        [
            Report::OtherReplicas {
                site: 2,
                prefix: "7q7q".to_owned(),
                last_op_at: "2025-01-04T00:00:00Z".to_owned()
            },
            Report::OtherReplicas {
                site: 3,
                prefix: "k2p9".to_owned(),
                last_op_at: "2025-01-05T00:00:00Z".to_owned()
            },
        ]
    );
}

/// A v1 workspace at `root`, with a database, and moved when `moved`.
fn workspace_at(root: &Path, moved: bool) {
    std::fs::create_dir_all(root.join(".nxs")).unwrap();
    std::fs::write(root.join(".nxs/db.sqlite"), "").unwrap();
    if moved {
        std::fs::write(root.join(".nxs/migrated.toml"), "format = 1\n").unwrap();
    }
}

#[test]
fn v1_workspaces_elsewhere_are_the_registered_and_default_ones_that_have_not_moved() {
    let f = Fixture::v1();
    let (around, base) = around(&f);
    let other = base.join("other");
    let moved = base.join("moved");
    let gone = base.join("gone");
    workspace_at(&other, false);
    workspace_at(&moved, true);
    let mcp = base.join("data/com.nxsflow.nxs");
    workspace_at(&mcp, false);
    std::fs::create_dir_all(base.join("home/.nexusflow")).unwrap();
    std::fs::write(
        base.join("home/.nexusflow/workspaces.toml"),
        format!(
            "[[workspace]]\nname = \"own\"\npath = {:?}\n\n[[workspace]]\nname = \"other\"\npath = {:?}\n\n[[workspace]]\nname = \"moved\"\npath = {:?}\n\n[[workspace]]\nname = \"gone\"\npath = {:?}\n",
            f.root(),
            other,
            moved,
            gone
        ),
    )
    .unwrap();

    let all = reports(&f, &around);
    let elsewhere = of(&all, "v1_workspace_elsewhere");

    let mut expected = vec![
        Report::V1WorkspaceElsewhere {
            path: other.join(".nxs").display().to_string(),
        },
        Report::V1WorkspaceElsewhere {
            path: mcp.join(".nxs").display().to_string(),
        },
    ];
    expected.sort_by_key(|r| serde_json::to_string(r).unwrap());
    let mut elsewhere = elsewhere;
    elsewhere.sort_by_key(|r| serde_json::to_string(r).unwrap());
    assert_eq!(elsewhere, expected);
    assert_eq!(
        of(&all, "v1_service"),
        [Report::V1Service { registered: true }],
        "the registry lists the workspace"
    );
}

#[test]
fn v1_service_says_when_the_workspace_is_not_registered() {
    let f = Fixture::v1();
    let (around, _) = around(&f);

    assert_eq!(
        of(&reports(&f, &around), "v1_service"),
        [Report::V1Service { registered: false }]
    );
}

#[cfg(unix)]
#[test]
fn v1_binaries_are_every_nxf_nxm_nxc_and_nxs_on_path_but_the_running_one() {
    use std::os::unix::fs::PermissionsExt;

    let f = Fixture::v1();
    let (mut around, base) = around(&f);
    let bin = base.join("bin");
    let script = |name: &str, version: &str| {
        let path = bin.join(name);
        std::fs::write(&path, format!("#!/bin/sh\necho \"{name} {version}\"\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let nxf = script("nxf", "1.4.0");
    let nxs = script("nxs", "2.0.0");
    script("other", "1.0.0");
    around.exe = Some(nxs.clone());

    let binaries = of(&reports(&f, &around), "v1_binary");

    assert_eq!(
        binaries,
        [Report::V1Binary {
            path: nxf.display().to_string(),
            version: Some("1.4.0".to_owned())
        }]
    );
}

#[cfg(unix)]
#[test]
fn a_v1_binary_that_hangs_or_floods_is_reported_without_a_version_within_its_timeout() {
    use std::os::unix::fs::PermissionsExt;

    let f = Fixture::v1();
    let (around, base) = around(&f);
    let bin = base.join("bin");
    let script = |name: &str, body: &str| {
        let path = bin.join(name);
        std::fs::write(&path, format!("#!/bin/sh\n{body}\n")).unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path
    };
    let hangs = script("nxm", "sleep 30");
    let floods = script("nxc", "yes nxc");
    let fails = script("nxf", "exit 3");
    let started = std::time::Instant::now();

    let mut binaries = of(&reports(&f, &around), "v1_binary");

    assert!(
        started.elapsed() < std::time::Duration::from_secs(10),
        "each binary is stopped after its timeout: {:?}",
        started.elapsed()
    );
    binaries.sort_by_key(|r| serde_json::to_string(r).unwrap());
    let mut expected: Vec<Report> = [floods, fails, hangs]
        .into_iter()
        .map(|path| Report::V1Binary {
            path: path.display().to_string(),
            version: None,
        })
        .collect();
    expected.sort_by_key(|r| serde_json::to_string(r).unwrap());
    assert_eq!(binaries, expected);
}

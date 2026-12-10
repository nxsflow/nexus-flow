//! NXS-192: the move proven on golden workspaces (RFC 0008, "How the move is proven"): v1
//! workspaces built with v1's own binary at schema 9 (`tests/golden/build.sh`), each moved with
//! `NXS_DATA_DIR` in a temporary directory, and its report checked byte for byte against the one
//! committed beside it. A workspace the move refuses is checked by its error the same way.
//!
//! The ids the run creates (the space, the run, its member and tag) differ on every run, so they
//! are written as `<space>`, `<run>`, `<member>` and `<tag>` before the comparison; every other
//! byte is the report's. `NXS_GOLDEN_BLESS=1` writes the expected files instead of checking them,
//! which only `build.sh` does, after it rebuilt the workspaces.

mod replay_run;

use std::path::{Path, PathBuf};
use std::process::Command as Process;

use nexus_flow_migrate::command::{self, Command, CommandError};
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::MigrationReport;
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::opened;
use nexus_flow_store::space::{init, DeviceKeys};
use replay_run::block_on;

/// A golden workspace copied into a fresh repository with its space, and the run's command.
struct Golden {
    name: &'static str,
    command: Command,
}

impl Golden {
    fn new(name: &'static str) -> Golden {
        let scratch =
            std::env::temp_dir().join(format!("nxs-golden-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&scratch);
        let repo = scratch.join("repo");
        std::fs::create_dir_all(&repo).unwrap();
        let repo = repo.canonicalize().unwrap();
        git(&repo, &["init", "-q", "-b", "main"]);
        std::fs::write(repo.join(".gitignore"), ".nxs/\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "Start"]);
        let path = scratch.join("data");
        let data = DataDir::resolve(Platform::Linux, move |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
        })
        .unwrap();
        let keys = DeviceKeys::File(data.root().join("device.keys"));
        block_on(init(&repo, &data, keys.clone())).unwrap();
        let nxs = repo.join(".nxs");
        std::fs::create_dir_all(&nxs).unwrap();
        for file in std::fs::read_dir(dir(name).join("nxs")).unwrap() {
            let file = file.unwrap().path();
            std::fs::copy(&file, nxs.join(file.file_name().unwrap())).unwrap();
        }
        let command = Command {
            dir: repo,
            data,
            keys,
            from: None,
            now: "2026-12-10T10:00:00Z".to_owned(),
            by: "nxs golden".to_owned(),
            around: Surroundings::default(),
        };
        Golden { name, command }
    }

    fn check(&self) -> Result<MigrationReport, CommandError> {
        let device = block_on(opened::repository(
            &self.command.dir,
            &self.command.data,
            self.command.keys.clone(),
        ))
        .unwrap();
        block_on(command::check(&self.command, &device))
    }

    fn migrate(&self) -> Result<MigrationReport, CommandError> {
        block_on(command::migrate(&self.command))
    }

    /// Checks `text` against the golden file `file`, or writes it there when blessing.
    fn expect(&self, file: &str, text: &str) {
        let path = dir(self.name).join(file);
        if std::env::var_os("NXS_GOLDEN_BLESS").is_some() {
            std::fs::write(&path, text).unwrap();
            return;
        }
        let expected =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert_eq!(
            text,
            expected,
            "{} differs from the golden file",
            path.display()
        );
    }
}

fn dir(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name)
}

fn git(dir: &Path, args: &[&str]) {
    let status = Process::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// The report as `nxs migrate` prints it, with the ids the run creates replaced, and a newline.
fn printed(report: &MigrationReport) -> String {
    let mut text = report.to_json();
    let ids = [
        ("space", Some(&report.space)),
        ("run", report.run.as_ref()),
        ("member", report.member.as_ref()),
        ("tag", report.tag.as_ref()),
    ];
    for (key, id) in ids {
        if let Some(id) = id {
            let quoted = serde_json::to_string(id).unwrap();
            text = text.replace(
                &format!("\"{key}\":{quoted}"),
                &format!("\"{key}\":\"<{key}>\""),
            );
        }
    }
    text.push('\n');
    text
}

/// A refusal as RFC 0001's error object, and a newline.
fn refused(error: &CommandError) -> String {
    let object = serde_json::json!({
        "error": { "code": error.code(), "msg": error.to_string() }
    });
    format!("{object}\n")
}

/// Checks, then moves, the golden workspace `name`, against `check.json` and `report.json`.
fn moves(name: &'static str) {
    let golden = Golden::new(name);

    let checked = golden.check().unwrap();
    let moved = golden.migrate().unwrap();

    golden.expect("check.json", &printed(&checked));
    golden.expect("report.json", &printed(&moved));
    assert!(moved.verified, "the move of {name} is verified");
}

#[test]
fn the_board_workspace_moves_with_its_golden_report() {
    moves("board");
}

#[test]
fn the_empty_workspace_moves_with_its_golden_report() {
    moves("empty");
}

#[test]
fn the_personal_todo_workspace_is_refused_with_its_golden_error() {
    let golden = Golden::new("personal-todo");

    let checked = golden.check().unwrap_err();
    let moved = golden.migrate().unwrap_err();

    golden.expect("check-error.json", &refused(&checked));
    golden.expect("error.json", &refused(&moved));
    assert_eq!(moved.code(), Some("unsupported_plugin"));
}

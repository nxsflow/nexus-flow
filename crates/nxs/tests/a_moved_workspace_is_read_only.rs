//! **The last v1 release opens a moved workspace read-only and says why** (NXS-84; RFC 0008 "The
//! marker", on the `v2` branch), through the real binary.
//!
//! v2's `nxs migrate` writes `.nxs/migrated.toml` and raises the header of `.nxs/db.sqlite` to a
//! schema no v1 binary speaks. Here the test does those two things by hand, the way the RFC writes
//! them, and then runs the three personas against the workspace: the board, the memories and the
//! chat threads still read; the notice on standard error says that the workspace moved, to which
//! space, and that `nxs migrate --undo` rolls the move back; every write is refused with the same
//! three things; and not a byte of the workspace changes.

use std::collections::BTreeMap;
use std::path::Path;

use nxs_test_support::Command;
use tempfile::TempDir;

const SPACE: &str = "sp-0f3a9c";
const TICKET: &str = "A ticket written before the move";
const MEMORY: &str = "MOVED-MEMORY: releases are cut from main";
const MESSAGE: &str = "a chat message written before the move";

fn bin(name: &str, dir: &Path) -> Command {
    let mut c = nxs_test_support::cargo_bin(name);
    c.current_dir(dir)
        .env("NXC_WORKER", "dry")
        .env("NXF_ACTOR", "alice")
        .env("NXM_ACTOR", "alice")
        .env("NXC_ACTOR", "alice")
        .env("NXF_DETERMINISTIC_IDS", "1");
    c
}

fn ok(name: &str, dir: &Path, args: &[&str]) -> (String, String) {
    let out = bin(name, dir)
        .args(args)
        .assert()
        .success()
        .get_output()
        .clone();
    (
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap(),
    )
}

/// A refused command, with v1's ordinary exit code for one: 1, not a panic's 101.
fn refused(name: &str, dir: &Path, args: &[&str]) -> String {
    let out = bin(name, dir)
        .args(args)
        .assert()
        .code(1)
        .get_output()
        .clone();
    format!(
        "{}{}",
        String::from_utf8(out.stdout).unwrap(),
        String::from_utf8(out.stderr).unwrap()
    )
}

/// A workspace with all three modules, one ticket, one memory and one chat thread — then moved.
fn moved_workspace() -> TempDir {
    let tmp = TempDir::new().unwrap();
    let dir = tmp.path();
    ok(
        "nxf",
        dir,
        &["init", "--quiet", "--plugin", "issue-tracker"],
    );
    ok("nxm", dir, &["init"]);
    ok("nxc", dir, &["init"]);
    ok(
        "nxf",
        dir,
        &[
            "create",
            "--type",
            "chore",
            "--title",
            TICKET,
            "--priority",
            "1",
            "--description",
            "on the board",
        ],
    );
    ok(
        "nxm",
        dir,
        &[
            "remember",
            MEMORY,
            "--key",
            "release-rule",
            "--introduction",
            "Releases are cut from main",
        ],
    );
    let roles = dir.join(".nxs-personas");
    std::fs::create_dir_all(&roles).unwrap();
    std::fs::write(
        roles.join("pm.yaml"),
        "handle: pm\nsystem_prompt: Plan the work.\njob_title: Product manager\n",
    )
    .unwrap();
    ok("nxc", dir, &["send", "--no-ref", "--to", "pm", MESSAGE]);

    // What `nxs migrate` writes (RFC 0008, "The marker").
    let ws = dir.join(".nxs");
    std::fs::write(
        ws.join("migrated.toml"),
        format!(
            "# .nxs/migrated.toml, written by nxs migrate. Remove only with nxs migrate --undo.\n\
             format = 1\nspace = \"{SPACE}\"\nrun = \"run-1\"\n\
             migrated_at = \"2026-11-20T21:00:00Z\"\nby = \"nxs 2.0.0\"\n\n\
             [header]\nuser_version = 9\napplication_id = 4\n"
        ),
    )
    .unwrap();
    let conn = rusqlite::Connection::open(ws.join("db.sqlite")).unwrap();
    conn.pragma_update(None, "user_version", 10).unwrap();
    conn.pragma_update(None, "application_id", 10).unwrap();
    drop(conn);
    tmp
}

/// Every file of the workspace directory with its bytes (the agent logs aside, which the dry worker
/// writes outside the store).
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir.join(".nxs"))
        .unwrap()
        .map(|e| e.unwrap().path())
        .filter(|p| p.is_file())
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&p).unwrap(),
            )
        })
        .collect()
}

/// Not a byte of the workspace changed: the files that differ are named, not dumped.
fn unchanged(before: &BTreeMap<String, Vec<u8>>, after: &BTreeMap<String, Vec<u8>>) {
    let changed: Vec<&String> = before
        .keys()
        .chain(after.keys())
        .filter(|name| before.get(*name) != after.get(*name))
        .collect();
    assert!(
        changed.is_empty(),
        "these files of the workspace changed: {changed:?}"
    );
}

fn says_why(text: &str) {
    assert!(
        text.contains("moved to NoCentralDB"),
        "says it moved:\n{text}"
    );
    assert!(text.contains(SPACE), "names the space:\n{text}");
    assert!(
        text.contains("nxs migrate --undo"),
        "names the way back:\n{text}"
    );
}

#[test]
fn the_board_the_memories_and_the_chat_threads_still_read_and_say_why() {
    let tmp = moved_workspace();
    let dir = tmp.path();
    let before = files(dir);

    let (board, notice) = ok("nxf", dir, &["list", "--json"]);
    assert!(board.contains(TICKET), "the board reads:\n{board}");
    says_why(&notice);

    let (memory, notice) = ok("nxm", dir, &["recall", "release-rule"]);
    assert!(memory.contains(MEMORY), "the memory reads:\n{memory}");
    says_why(&notice);

    let (chat, notice) = ok("nxc", dir, &["search", "before the move", "--json"]);
    assert!(chat.contains(MESSAGE), "the chat thread reads:\n{chat}");
    says_why(&notice);

    unchanged(&before, &files(dir));
}

#[test]
fn every_write_is_refused_and_says_why() {
    let tmp = moved_workspace();
    let dir = tmp.path();
    let before = files(dir);

    says_why(&refused(
        "nxf",
        dir,
        &[
            "create",
            "--type",
            "chore",
            "--title",
            "after the move",
            "--priority",
            "1",
            "--description",
            "refused",
        ],
    ));
    says_why(&refused(
        "nxm",
        dir,
        &[
            "remember",
            "after the move",
            "--key",
            "late",
            "--introduction",
            "refused",
        ],
    ));
    says_why(&refused(
        "nxc",
        dir,
        &["send", "--no-ref", "--to", "pm", "after the move"],
    ));

    // With `--json`, the refusal is v1's ordinary error envelope on stdout.
    let out = bin("nxf", dir)
        .args([
            "create",
            "--type",
            "chore",
            "--title",
            "after the move",
            "--priority",
            "1",
            "--description",
            "refused",
            "--json",
        ])
        .assert()
        .code(1)
        .get_output()
        .clone();
    let envelope: serde_json::Value =
        serde_json::from_slice(&out.stdout).expect("the error envelope on stdout");
    assert_eq!(envelope["error"]["kind"], "conflict", "{envelope}");
    says_why(envelope["error"]["msg"].as_str().unwrap());

    unchanged(&before, &files(dir));
    let (board, _) = ok("nxf", dir, &["list", "--json"]);
    assert!(!board.contains("after the move"), "{board}");
}

#[test]
fn doctor_and_migrate_name_the_move_instead_of_upgrade_nxs() {
    let tmp = moved_workspace();
    let dir = tmp.path();
    let before = files(dir);

    let (report, _) = ok("nxs", dir, &["doctor"]);
    says_why(&report);
    assert!(!report.contains("upgrade nxs"), "{report}");
    let (json, _) = ok("nxs", dir, &["doctor", "--json"]);
    let json: serde_json::Value = serde_json::from_str(&json).unwrap();
    assert_eq!(json["schema_status"], "moved", "{json}");
    says_why(json["moved"].as_str().expect("the notice"));

    let refusal = refused("nxs", dir, &["migrate"]);
    says_why(&refusal);
    assert!(!refusal.contains("upgrade nxs"), "{refusal}");

    unchanged(&before, &files(dir));
}

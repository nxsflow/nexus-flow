//! NXS-189: `nxs migrate [--check] [--from <path>] [--undo] [--md]` (RFC 0008, "The command",
//! "What the move reports"): prints the report as JSON, or as Markdown with `--md`; `--check`
//! writes nothing; each command gives what its `Engine` counterpart returns; each refusal prints
//! RFC 0008's code.
//!
//! NXS-378: a run that withholds the text of a note that moved with it, as a late redaction does,
//! lists the note in `reports` as `redacted_in_history`, and says on stderr, in every format, that
//! the text is hidden from every read but stays in the change history of every member and at the
//! relay, and that a secret in it must be rotated.
//!
//! NXS-396, with the owner's answer to NXS-394: the report of `--undo` lists every deleted ticket
//! that a member other than the migration member changed as `changed_after_move`; a refusal with
//! `verification_failed` prints the run's whole report beside the error object, with the
//! refusal's exit code, and with `--md` the mismatches follow the error as a table.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, json, nxs, options, scratch, stderr, stdout};
use nexus_flow_facade::migrate_testing::{
    failed_verification, late_redaction, set_surroundings, v1_workspace, Surroundings,
};
use nexus_flow_facade::{testing, Engine, MigrateOptions, MigrationReport, TicketUpdate};
use serde_json::Value;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// A git repository given its space by `nxs init`, with a committed decision file and a v1
/// workspace in `.nxs/`. `nxs migrate` looks around it in folders that hold nothing.
struct Repo {
    base: PathBuf,
    space: String,
}

impl Repo {
    fn new(test: &str) -> Repo {
        set_surroundings(Some(Surroundings::default()));
        let base = scratch(test);
        let repo = base.join("repo");
        git(&repo, &["init", "-q", "-b", "main"]);
        fs::create_dir_all(repo.join("factory/decisions")).unwrap();
        fs::write(
            repo.join("factory/decisions/2025-01-01-NXS-1-the-first-decision.md"),
            "# 2025-01-01 · NXS-1 · The first decision\n\n- Decided by: ana\n- Why: one line\n- Instead of: the other line\n- Topics: migration\n",
        )
        .unwrap();
        fs::write(repo.join(".gitignore"), ".nxs/\n").unwrap();
        git(&repo, &["add", "."]);
        git(&repo, &["commit", "-q", "-m", "Start"]);
        let out = nxs(&base, &repo, &["init"]);
        assert_eq!(out.code, 0, "{}", stdout(&out));
        let space = json(&out)["space"].as_str().unwrap().to_owned();
        v1_workspace(&repo);
        Repo { base, space }
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn nxs(&self, args: &[&str]) -> nxs::Outcome {
        nxs(&self.base, &self.repo(), args)
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.repo(),
            options(&self.base.join("data")),
        ))
        .unwrap()
    }

    /// The report `nxs migrate --check` prints, as the engine gives it.
    fn engine_check(&self) -> MigrationReport {
        block_on(self.engine().migrate_check(MigrateOptions::default())).unwrap()
    }
}

/// Every file under `dir` with its bytes.
fn files(dir: &Path) -> Vec<(PathBuf, Vec<u8>)> {
    let mut out = Vec::new();
    for entry in fs::read_dir(dir).unwrap().flatten() {
        out.push((entry.path(), fs::read(entry.path()).unwrap()));
    }
    out.sort();
    out
}

/// The error object's kind.
fn kind(out: &nxs::Outcome) -> String {
    assert_eq!(out.code, 1, "{}", stdout(out));
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

/// The golden file `name`, with the space each test draws anew filled in.
fn golden(name: &str, space: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    fs::read_to_string(&path)
        .unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
        .replace("{space}", space)
}

#[test]
fn migrate_moves_and_prints_the_report_the_run_stores() {
    let repo = Repo::new("migrate-move");

    let out = repo.nxs(&["migrate"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["state"], "complete");
    assert_eq!(printed["verified"], true);
    assert_eq!(printed["space"], repo.space.as_str());
    let mut stored = serde_json::to_value(repo.engine_check()).unwrap();
    stored["state"] = Value::from("complete");
    assert_eq!(printed, stored, "the CLI prints what the engine stores");
}

#[test]
fn check_writes_nothing_and_prints_what_the_engine_gives() {
    let repo = Repo::new("migrate-check");
    let before = files(&repo.repo().join(".nxs"));

    let out = repo.nxs(&["migrate", "--check"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        files(&repo.repo().join(".nxs")),
        before,
        ".nxs/ is unchanged"
    );
    assert_eq!(stdout(&out), format!("{}\n", repo.engine_check().to_json()));
    assert_eq!(json(&out)["state"], "checked");
    assert_eq!(json(&out)["run"], Value::Null);
    let moved = repo.nxs(&["migrate"]);
    assert_eq!(json(&moved)["state"], "complete", "the check moved nothing");
}

#[test]
fn check_on_a_moved_workspace_prints_the_stored_report_as_checked() {
    let repo = Repo::new("migrate-check-moved");
    let moved = json(&repo.nxs(&["migrate"]));

    let checked = json(&repo.nxs(&["migrate", "--check"]));

    let mut expected = moved;
    expected["state"] = Value::from("checked");
    assert_eq!(checked, expected);
}

#[test]
fn undo_prints_the_run_it_rolled_back_as_undone() {
    let repo = Repo::new("migrate-undo");
    let moved = json(&repo.nxs(&["migrate"]));

    let out = repo.nxs(&["migrate", "--undo"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let mut expected = moved;
    expected["state"] = Value::from("undone");
    assert_eq!(json(&out), expected);
    assert!(!repo.repo().join(".nxs/migrated.toml").exists());
}

#[test]
fn from_moves_the_workspace_it_names() {
    let repo = Repo::new("migrate-from");
    let elsewhere = repo.base.join("elsewhere");
    fs::rename(repo.repo().join(".nxs"), &elsewhere).unwrap();

    let out = repo.nxs(&["migrate", "--from", elsewhere.to_str().unwrap()]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["workspace"]["path"], elsewhere.to_str().unwrap());
    assert!(elsewhere.join("migrated.toml").is_file());
}

#[test]
fn the_same_local_copy_prints_the_same_bytes_as_the_golden_files() {
    let repo = Repo::new("migrate-golden");

    for (args, name) in [
        (vec!["migrate", "--check"], "migrate-check.json"),
        (vec!["--md", "migrate", "--check"], "migrate-check.md"),
    ] {
        let first = repo.nxs(&args);
        let second = repo.nxs(&args);
        assert_eq!(first.code, 0, "{args:?}: {}", stdout(&first));
        assert_eq!(stdout(&first), golden(name, &repo.space), "{args:?}");
        assert_eq!(second.stdout, first.stdout, "{args:?}: the same bytes");
    }
}

#[test]
fn outside_a_repository_it_refuses_with_no_space() {
    let base = scratch("migrate-no-space");

    let out = nxs(&base, &base.join("repo"), &["migrate"]);

    assert_eq!(kind(&out), "no_space");
}

#[test]
fn with_nothing_to_move_it_refuses_with_nothing_to_migrate() {
    let repo = Repo::new("migrate-nothing");
    fs::remove_dir_all(repo.repo().join(".nxs")).unwrap();
    fs::remove_dir_all(repo.repo().join("factory/decisions")).unwrap();

    assert_eq!(kind(&repo.nxs(&["migrate"])), "nothing_to_migrate");
    assert_eq!(
        kind(&repo.nxs(&["migrate", "--check"])),
        "nothing_to_migrate"
    );
}

#[test]
fn a_workspace_v1_cannot_read_is_refused_with_v1_unreadable() {
    let repo = Repo::new("migrate-unreadable");
    fs::write(repo.repo().join(".nxs/replica.toml"), "site_id = [").unwrap();

    assert_eq!(kind(&repo.nxs(&["migrate", "--check"])), "v1_unreadable");
}

#[test]
fn a_device_that_is_not_an_admin_is_refused_with_not_admin() {
    let repo = Repo::new("migrate-not-admin");
    let setup = options(&repo.base.join("data"));
    let admin = block_on(testing::paired_agent(
        &setup.data,
        setup.keys.clone(),
        &repo.base.join("second-admin"),
    ));
    block_on(testing::demote_device(
        &setup.data,
        setup.keys,
        repo.space.parse().unwrap(),
        &admin,
    ));
    let before = files(&repo.repo().join(".nxs"));

    assert_eq!(kind(&repo.nxs(&["migrate", "--check"])), "not_admin");
    assert_eq!(kind(&repo.nxs(&["migrate"])), "not_admin");
    assert_eq!(files(&repo.repo().join(".nxs")), before, "nothing changed");
}

/// The warning `nxs migrate` prints on stderr for the note `note` of the ticket `ticket`.
fn redaction_warning(ticket: &str, note: &str) -> String {
    format!(
        "warning: the redacted note {note} of {ticket} is hidden from every read, but its text \
         stays in the change history of every member and at the relay; rotate any secret it held\n"
    )
}

#[test]
fn a_late_redaction_says_the_text_stays_in_the_change_history() {
    let repo = Repo::new("migrate-late-redaction");
    let moved = repo.nxs(&["migrate"]);
    assert_eq!(moved.code, 0, "{}", stdout(&moved));
    assert_eq!(stderr(&moved), "", "a first run writes no redacted text");
    let note = late_redaction(&repo.repo());

    let out = repo.nxs(&["migrate"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["state"], "caught_up");
    let entries: Vec<&Value> = printed["reports"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "redacted_in_history")
        .collect();
    assert_eq!(entries.len(), 1, "{printed}");
    assert_eq!(entries[0]["note"], note.as_str());
    let ticket = entries[0]["ticket"].as_str().unwrap().to_owned();
    assert_eq!(stderr(&out), redaction_warning(&ticket, &note));

    let md = repo.nxs(&["--md", "migrate", "--check"]);
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert!(
        stdout(&md).contains(&format!(
            "- `redacted_in_history`: ticket `{ticket}`, note `{note}`\n"
        )),
        "{}",
        stdout(&md)
    );
    assert_eq!(stderr(&md), redaction_warning(&ticket, &note));
}

#[test]
fn a_check_before_the_catch_up_warns_of_a_pending_late_redaction() {
    let repo = Repo::new("migrate-pending-redaction");
    let moved = repo.nxs(&["migrate"]);
    assert_eq!(moved.code, 0, "{}", stdout(&moved));
    let note = late_redaction(&repo.repo());

    let out = repo.nxs(&["migrate", "--check"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["state"], "checked");
    let entries: Vec<&Value> = printed["reports"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "redacted_in_history")
        .collect();
    assert_eq!(entries.len(), 1, "{printed}");
    assert_eq!(entries[0]["note"], note.as_str());
    assert_eq!(entries[0]["pending"], true, "{printed}");
    let ticket = entries[0]["ticket"].as_str().unwrap().to_owned();
    assert_eq!(warnings(&out), pending_warning(&ticket, &note));

    let md = repo.nxs(&["--md", "migrate", "--check"]);
    assert_eq!(md.code, 0, "{}", stdout(&md));
    assert!(
        stdout(&md).contains(&format!(
            "- `redacted_in_history`: ticket `{ticket}`, note `{note}`, pending `true`\n"
        )),
        "{}",
        stdout(&md)
    );
    assert_eq!(warnings(&md), pending_warning(&ticket, &note));
}

/// The warning `nxs migrate --check` prints for a late redaction a catch-up has yet to write.
fn pending_warning(ticket: &str, note: &str) -> String {
    format!(
        "warning: the pending redaction of note {note} of {ticket} will hide it from every read, \
         but its text stays in the change history of every member and at the relay; rotate any \
         secret it held\n"
    )
}

/// The `warning:` lines `out` printed on stderr, without the notes beside them.
fn warnings(out: &nxs::Outcome) -> String {
    stderr(out)
        .lines()
        .filter(|l| l.starts_with("warning:"))
        .map(|l| format!("{l}\n"))
        .collect()
}

#[test]
fn undo_lists_the_tickets_another_member_changed_as_changed_after_move() {
    let repo = Repo::new("migrate-undo-changed");
    let moved = json(&repo.nxs(&["migrate"]));
    let engine = repo.engine();
    let key = block_on(engine.ticket_search("Dark mode")).unwrap()[0]
        .key
        .clone();
    block_on(engine.ticket_update(
        &key,
        TicketUpdate {
            set: vec![("title".to_owned(), "Dark mode, changed in v2".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(engine);

    let out = repo.nxs(&["migrate", "--undo"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    let entries: Vec<&Value> = printed["reports"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|r| r["kind"] == "changed_after_move")
        .collect();
    assert_eq!(entries.len(), 1, "{printed}");
    assert_eq!(entries[0]["ticket"], key.as_str());
    assert_eq!(entries[0]["v1"], "6j6v.bbbb");
    let members = entries[0]["members"].as_array().unwrap();
    assert_eq!(members.len(), 1, "{printed}");
    assert_ne!(members[0], moved["member"], "the move is not listed");
}

#[test]
fn undo_in_markdown_lists_a_changed_ticket() {
    let repo = Repo::new("migrate-undo-changed-md");
    assert_eq!(repo.nxs(&["migrate"]).code, 0);
    let engine = repo.engine();
    let key = block_on(engine.ticket_search("Dark mode")).unwrap()[0]
        .key
        .clone();
    block_on(engine.ticket_update(
        &key,
        TicketUpdate {
            set: vec![("title".to_owned(), "Changed".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(engine);

    let out = repo.nxs(&["--md", "migrate", "--undo"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    let line = format!("- `changed_after_move`: ticket `{key}`, v1 `6j6v.bbbb`, members `[\"");
    assert!(stdout(&out).contains(&line), "{}", stdout(&out));
}

/// A moved repository whose run's verifying failed, and the mismatch it found.
fn failed(test: &str) -> (Repo, nexus_flow_facade::MigrationMismatch) {
    let repo = Repo::new(test);
    assert_eq!(repo.nxs(&["migrate"]).code, 0);
    let options = options(&repo.base.join("data"));
    let mismatch = block_on(failed_verification(
        &repo.repo(),
        &options.data,
        options.keys,
    ));
    (repo, mismatch)
}

#[test]
fn a_verification_failed_refusal_prints_the_runs_report_beside_the_error() {
    let (repo, mismatch) = failed("migrate-verification-failed");
    let stored = block_on(repo.engine().migrate_check(MigrateOptions::default()))
        .map(|_| ())
        .unwrap_err();
    let nexus_flow_facade::Error::Migrate(stored) = stored else {
        panic!("refused with {stored}");
    };
    let stored = serde_json::to_value(stored.report().unwrap()).unwrap();

    for args in [&["migrate"][..], &["migrate", "--check"][..]] {
        let out = repo.nxs(args);

        assert_eq!(kind(&out), "verification_failed", "{args:?}");
        let printed = json(&out);
        let keys: Vec<&String> = printed.as_object().unwrap().keys().collect();
        assert_eq!(keys, ["error", "report"], "{printed}");
        assert!(printed["error"]["msg"]
            .as_str()
            .unwrap()
            .contains("1 mismatches"));
        assert_eq!(printed["report"], stored, "{args:?}");
        assert_eq!(printed["report"]["state"], "verification_failed");
        assert_eq!(
            printed["report"]["mismatches"],
            serde_json::to_value(vec![&mismatch]).unwrap()
        );
    }
}

#[test]
fn a_verification_failed_refusal_in_markdown_follows_the_error_with_the_mismatches() {
    let (repo, _) = failed("migrate-verification-failed-md");

    let out = repo.nxs(&["--md", "migrate"]);

    assert_eq!(out.code, 1);
    assert_eq!(stdout(&out), "");
    let printed = stderr(&out);
    let (error, table) = printed.split_once("\n\n").unwrap();
    assert!(error.starts_with("error: verifying the run "), "{printed}");
    assert_eq!(
        table,
        "| kind | item | field | v1 | v2 |\n\
         | --- | --- | --- | --- | --- |\n\
         | `ticket` | `6j6v.bbbb` | `title` | `Dark mode` | `Changed in v2` |\n"
    );
}

#[test]
fn help_names_changed_after_move_and_the_report_beside_verification_failed() {
    let repo = Repo::new("migrate-help");

    let out = repo.nxs(&["migrate", "--help"]);

    assert_eq!(out.code, 0, "{}", stderr(&out));
    let help = stdout(&out);
    assert!(help.contains("changed_after_move"), "{help}");
    assert!(help.contains("verification_failed"), "{help}");
    assert!(help.contains("\"report\""), "{help}");
}

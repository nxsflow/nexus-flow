//! NXS-186: a run of the move, from the v1 workspace on disk to a verified space (RFC 0008, "A
//! second run, and a run that stopped", "Verifying"). A second run looks up the workspace's runs
//! through `byWorkspace` and the replica's ops through `byOrigin`: it starts a run, carries on one
//! that stopped, finds one complete, or refuses one whose verification failed. A run stopped after
//! any change and carried on gives the space an uninterrupted run gives, and a difference between
//! v1 and the space sets `verificationFailed` with the v1 value and the space's.

mod fixture;
mod replay_run;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::process::Command;

use fixture::Fixture;
use nexus_flow_core::model::{EdgeKind, Op as CoreOp};
use nexus_flow_core::store::Store;
use nexus_flow_migrate::marker;
use nexus_flow_migrate::run::{self, Input, MigrateError, Migrated, Mismatch, Started, State};
use nexus_flow_migrate::verify::{FIELD_TITLE, KIND_TICKET};
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::decisions::{self, DecisionFilter};
use nexus_flow_store::migration::replay::{self, MovedTicket, StoredRecord};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};
use nexus_flow_store::tickets::{self, TicketUpdate};
use nexus_memory::store::MemoryStore;
use replay_run::block_on;

/// The workspace's identity: its stream id, as the fixture binds it.
const WORKSPACE: &str = "nxsflow-nexus-flow";

/// A git repository on `main` with its space, holding a v1 workspace in `.nxs/`, and the device's
/// data directory.
struct Repo {
    v1: Fixture,
    data: DataDir,
    _data_dir: PathBuf,
}

impl Repo {
    fn new(test: &str, ops: &[CoreOp]) -> Repo {
        let v1 = Fixture::v1();
        let root = v1.root().to_path_buf();
        git(&root, &["init", "-q", "-b", "main"]);
        std::fs::create_dir_all(root.join("factory/decisions")).unwrap();
        std::fs::write(
            root.join("factory/decisions/2025-01-01-NXS-1-the-first-decision.md"),
            "# 2025-01-01 · NXS-1 · The first decision\n\n- Decided by: ana\n- Why: one line\n- Instead of: the other line\n- Topics: migration\n",
        )
        .unwrap();
        std::fs::write(root.join(".gitignore"), ".nxs/\n").unwrap();
        git(&root, &["add", "."]);
        git(&root, &["commit", "-q", "-m", "Start"]);
        let dir = std::env::temp_dir().join(format!("nxs-run-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.clone();
        let data = DataDir::resolve(Platform::Linux, move |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
        })
        .unwrap();
        let repo = Repo {
            v1,
            data,
            _data_dir: dir,
        };
        block_on(init(&root, &repo.data, repo.keys())).unwrap();
        insert(&repo.v1, ops);
        repo
    }

    fn keys(&self) -> DeviceKeys {
        DeviceKeys::File(self.data.root().join("device.keys"))
    }

    fn input(&self) -> Input {
        Input {
            repo: self.v1.root().to_path_buf(),
            data: self.data.clone(),
            keys: self.keys(),
            workspace: self.v1.nxs(),
            now: "2026-12-08T10:00:00Z".to_owned(),
            by: "nxs test".to_owned(),
        }
    }

    fn device(&self) -> Opened {
        block_on(opened::repository(self.v1.root(), &self.data, self.keys())).unwrap()
    }

    fn migrate(&self) -> Result<Migrated, MigrateError> {
        block_on(run::migrate(&self.input()))
    }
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

/// Writes `ops` into the fixture's log, as v1 stores them.
fn insert(v1: &Fixture, ops: &[CoreOp]) {
    let rows: Vec<fixture::Op> = ops
        .iter()
        .map(|op| fixture::Op {
            op_id: &op.op_id,
            lamport: op.lamport,
            site: op.site,
            domain: &op.domain,
            target_kind: &op.target_kind,
            target_id: &op.target_id,
            field: &op.field,
            op_type: &op.op_type,
            value: op.value.as_deref(),
            author: Some(&op.author),
            wall_clock: Some(&op.wall_clock),
            key_id: op.key_id.as_deref(),
            sig: op.sig.as_deref(),
            provenance: if op.sig.is_some() { "own" } else { "unsigned" },
        })
        .collect();
    v1.insert(&rows);
}

/// A small v1 log: items with fields, an edge, a label, a note, a closed item, and two memories.
fn log() -> Vec<CoreOp> {
    let mut flow = Store::open_in_memory(1);
    flow.set_wall_clock("2025-01-01T00:00:00Z");
    flow.create_item("6j6v.aaaa", "bug", "Crash on start", "ana");
    flow.create_item("6j6v.bbbb", "feature", "Dark mode", "bo");
    flow.add_edge("6j6v.bbbb", "6j6v.aaaa", EdgeKind::Dep, "bo");
    flow.add_label("6j6v.aaaa", "ui", "ana");
    flow.add_note("6j6v.aaaa", "Seen on Linux.", "bo");
    flow.set_field("6j6v.aaaa", "status", Some("closed".to_owned()), "ana");
    let mut memory = MemoryStore::open_in_memory(1);
    memory.set_wall_clock("2025-02-01T00:00:00Z");
    memory.remember("auth", "Tokens expire after an hour.", "ana");
    memory.remember("style", "Short sentences.", "bo");
    let mut ops = flow.export();
    ops.extend(memory.export());
    ops
}

/// What the space holds after a run, with each key's tag left out: two spaces mint with tags of
/// their own.
#[derive(Debug, PartialEq, Eq)]
struct Space {
    tickets: BTreeMap<String, MovedTicket>,
    notes: BTreeMap<String, Vec<(String, String, String)>>,
    records: Vec<StoredRecord>,
    decisions: Vec<(String, String, String)>,
    /// How many tags the keys were minted with.
    tags: usize,
}

fn space(device: &Opened, run: &str) -> Space {
    let resumed = block_on(replay::resume(device, run)).unwrap();
    let mut tickets = block_on(replay::moved(device, &resumed.tickets)).unwrap();
    let mut tags = Vec::new();
    for ticket in tickets.values_mut() {
        let (tag, number) = ticket.key.split_once('.').unwrap();
        if !tags.contains(&tag.to_owned()) {
            tags.push(tag.to_owned());
        }
        ticket.key = number.to_owned();
    }
    let notes = block_on(replay::notes_by_ticket(device, &resumed.tickets))
        .unwrap()
        .into_iter()
        .map(|(item, notes)| {
            let mut notes: Vec<_> = notes
                .into_iter()
                .map(|n| (n.body, n.created_at, n.created_by))
                .collect();
            // Notes of the same time come in the order of their object ids, which differ.
            notes.sort();
            (item, notes)
        })
        .collect();
    let mut decisions: Vec<(String, String, String)> =
        block_on(decisions::list_full(device, &DecisionFilter::default()))
            .unwrap()
            .into_iter()
            .map(|d| (d.handle, d.title, d.body))
            .collect();
    decisions.sort();
    Space {
        tickets,
        notes,
        records: block_on(replay::records(device, run)).unwrap(),
        decisions,
        tags: tags.len(),
    }
}

/// The state the space records for the run `run`.
fn stored_state(device: &Opened, run: &str) -> String {
    block_on(replay::runs(device, WORKSPACE))
        .unwrap()
        .into_iter()
        .find(|r| r.id == run)
        .unwrap()
        .state
}

#[test]
fn with_no_run_the_move_starts_one_marks_the_workspace_and_ends_complete_and_verified() {
    let repo = Repo::new("start", &log());
    let moved = repo.migrate().unwrap();
    assert_eq!(moved.state, State::Complete);
    assert_eq!(moved.mismatches, Vec::<Mismatch>::new());
    let device = repo.device();
    assert_eq!(stored_state(&device, &moved.run), "complete");
    let marker = marker::read(&repo.v1.nxs())
        .unwrap()
        .expect("the workspace is marked");
    assert_eq!(marker.run, moved.run);
    let moved_space = space(&device, &moved.run);
    assert_eq!(moved_space.tickets.len(), 2);
    assert_eq!(moved_space.decisions.len(), 3, "two memories and one file");
    assert_eq!(moved_space.tags, 1, "one migration member's tag");
}

#[test]
fn a_second_run_after_a_complete_one_is_already_complete_and_writes_nothing() {
    let repo = Repo::new("again", &log());
    let first = repo.migrate().unwrap();
    let before = space(&repo.device(), &first.run);
    let second = repo.migrate().unwrap();
    assert_eq!(second.state, State::AlreadyComplete);
    assert_eq!(second.run, first.run);
    let device = repo.device();
    assert_eq!(block_on(replay::runs(&device, WORKSPACE)).unwrap().len(), 1);
    assert_eq!(space(&device, &first.run), before);
}

#[test]
fn a_complete_run_writes_the_marker_where_the_replica_has_none() {
    let repo = Repo::new("remark", &log());
    let first = repo.migrate().unwrap();
    // A replica with no marker: its header is v1's, as on a second clone.
    marker::undo(&repo.v1.nxs()).unwrap();
    let second = repo.migrate().unwrap();
    assert_eq!(second.state, State::AlreadyComplete);
    assert_eq!(
        marker::read(&repo.v1.nxs()).unwrap().map(|m| m.run),
        Some(first.run)
    );
}

#[test]
fn a_run_killed_after_any_change_and_carried_on_gives_the_same_space() {
    let ops = log();
    let whole = Repo::new("whole", &ops);
    let uninterrupted = whole.migrate().unwrap();
    let expected = space(&whole.device(), &uninterrupted.run);
    let mut stop = 0;
    loop {
        let repo = Repo::new(&format!("killed-{stop}"), &ops);
        let Started::Moving(mut migration) =
            block_on(run::Migration::start(&repo.input())).unwrap()
        else {
            panic!("a first run starts");
        };
        let mut more = true;
        for _ in 0..stop {
            more = block_on(migration.step()).unwrap();
            if !more {
                break;
            }
        }
        let run = migration.run().to_owned();
        drop(migration);
        let carried = repo.migrate().unwrap();
        assert_eq!(
            carried.state,
            State::Complete,
            "stopped after {stop} changes"
        );
        assert_eq!(
            carried.run, run,
            "the stopped run is carried on, not a new one"
        );
        let device = repo.device();
        assert_eq!(
            space(&device, &run),
            expected,
            "stopped after {stop} changes"
        );
        assert_eq!(block_on(replay::runs(&device, WORKSPACE)).unwrap().len(), 1);
        if !more {
            break;
        }
        stop += 1;
    }
    assert!(stop > 8, "the run took {stop} changes");
}

#[test]
fn a_mismatch_sets_verification_failed_and_lists_the_v1_and_the_space_value() {
    let repo = Repo::new("mismatch", &log());
    let Started::Moving(mut migration) = block_on(run::Migration::start(&repo.input())).unwrap()
    else {
        panic!("a first run starts");
    };
    while block_on(migration.step()).unwrap() {}
    let run = migration.run().to_owned();
    drop(migration);
    let device = repo.device();
    let resumed = block_on(replay::resume(&device, &run)).unwrap();
    let key = block_on(replay::moved(&device, &resumed.tickets)).unwrap()["6j6v.bbbb"]
        .key
        .clone();
    block_on(tickets::update(
        &device,
        &key,
        TicketUpdate {
            set: vec![("title".to_owned(), "Changed in v2".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(device);

    let refused = repo.migrate().unwrap_err();
    let expected = vec![Mismatch {
        kind: KIND_TICKET.to_owned(),
        item: "6j6v.bbbb".to_owned(),
        field: FIELD_TITLE.to_owned(),
        v1: Some("Dark mode".to_owned()),
        space: Some("Changed in v2".to_owned()),
    }];
    match &refused {
        MigrateError::VerificationFailed {
            run: failed,
            mismatches,
        } => {
            assert_eq!(failed, &run);
            assert_eq!(mismatches, &expected);
        }
        other => panic!("refused with {other}"),
    }
    assert_eq!(refused.code(), Some("verification_failed"));
    assert_eq!(stored_state(&repo.device(), &run), "verificationFailed");

    match repo.migrate().unwrap_err() {
        MigrateError::VerificationFailed { mismatches, .. } => {
            assert_eq!(
                mismatches, expected,
                "a second run refuses with the mismatches"
            )
        }
        other => panic!("refused with {other}"),
    }
}

#[test]
fn an_undone_run_is_followed_by_a_new_run() {
    let repo = Repo::new("undone", &log());
    let first = repo.migrate().unwrap();
    block_on(replay::end_run(
        &repo.device(),
        &first.run,
        "undone",
        "2026-12-08T11:00:00Z",
        None,
    ))
    .unwrap();
    marker::undo(&repo.v1.nxs()).unwrap();
    let second = repo.migrate().unwrap();
    assert_eq!(second.state, State::Complete);
    assert_ne!(second.run, first.run);
}

#[test]
fn a_complete_run_with_ops_the_space_has_no_record_of_hands_them_to_the_catch_up() {
    let repo = Repo::new("late", &log());
    let first = repo.migrate().unwrap();
    let mut late = Store::open_in_memory(3);
    late.set_wall_clock("2025-03-01T00:00:00Z");
    late.create_item("k2p9.cccc", "chore", "Late item", "cy");
    let late_ops = late.export();
    insert(&repo.v1, &late_ops);
    match repo.migrate().unwrap_err() {
        MigrateError::CatchUp { run, ops } => {
            assert_eq!(run, first.run);
            assert_eq!(
                ops,
                late_ops
                    .iter()
                    .map(|op| op.op_id.clone())
                    .collect::<Vec<_>>()
            );
        }
        other => panic!("refused with {other}"),
    }
}

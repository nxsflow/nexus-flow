//! NXS-187: a replica that holds ops the space has no record of catches them up (RFC 0008,
//! "Several devices"). The second device, after its v2 database has synced the space, writes its
//! marker and replays its late ops, one change each with its record. Where v2 has changed a value
//! since the move, v2's value stays, the op's record is `lateConflict`, and the run reports both
//! values. A worktree shares its root's `.nxs/`, so it is the same replica and already complete.
//! A redaction that arrives late withholds the note that already moved with its text.

mod fixture;
mod moved_repo;
mod replay_run;

use moved_repo::{git, insert, log, Repo};
use nexus_flow_core::model::Op as CoreOp;
use nexus_flow_core::store::Store;
use nexus_flow_migrate::catch_up::KIND_LATE_CONFLICT;
use nexus_flow_migrate::marker;
use nexus_flow_migrate::run::{Mismatch, State};
use nexus_flow_store::migration::replay::{self, Field, Outcome};
use nexus_flow_store::tickets::{self, TicketUpdate};
use replay_run::block_on;

/// The ops a second replica, site 3, writes after it has seen `seen`, in its own order.
fn late(seen: &[CoreOp], write: impl FnOnce(&mut Store)) -> Vec<CoreOp> {
    let mut store = Store::open_in_memory(3);
    let flow: Vec<CoreOp> = seen
        .iter()
        .filter(|op| op.domain == "task")
        .cloned()
        .collect();
    store.apply(&flow);
    store.set_wall_clock("2025-03-01T00:00:00Z");
    write(&mut store);
    store
        .export()
        .into_iter()
        .filter(|op| op.site == 3)
        .collect()
}

/// The ticket key of the v1 item `item` the run `run` wrote.
fn key(repo: &Repo, run: &str, item: &str) -> String {
    let device = repo.device();
    let resumed = block_on(replay::resume(&device, run)).unwrap();
    block_on(replay::moved(&device, &resumed.tickets)).unwrap()[item]
        .key
        .clone()
}

#[test]
fn late_ops_land_and_a_field_changed_in_v2_keeps_v2s_value_and_reports_both() {
    let base = log();
    let repo = Repo::new("catch-up", &base);
    let first = repo.migrate().unwrap();
    // v2 changes a title after the move.
    let device = repo.device();
    block_on(tickets::update(
        &device,
        &key(&repo, &first.run, "6j6v.bbbb"),
        TicketUpdate {
            set: vec![("title".to_owned(), "Changed in v2".to_owned())],
            ..TicketUpdate::default()
        },
    ))
    .unwrap();
    drop(device);
    // The second device's replica: the same log, and ops it wrote and never pushed.
    let late_ops = late(&base, |s| {
        s.set_field("6j6v.bbbb", "title", Some("Late title".to_owned()), "cy");
        s.set_field("6j6v.aaaa", "priority", Some("P1".to_owned()), "cy");
        s.create_item("k2p9.cccc", "chore", "Late item", "cy");
        s.add_note("6j6v.aaaa", "Also on macOS.", "cy");
    });
    insert(&repo.v1, &late_ops);
    marker::undo(&repo.v1.nxs()).unwrap();

    let caught = repo.migrate().unwrap();
    assert_eq!(caught.state, State::CaughtUp);
    assert_eq!(
        caught.run, first.run,
        "the catch-up extends the space's run"
    );
    assert_eq!(
        caught.late_conflicts,
        vec![Mismatch {
            kind: KIND_LATE_CONFLICT.to_owned(),
            item: "6j6v.bbbb".to_owned(),
            field: "title".to_owned(),
            v1: Some("Late title".to_owned()),
            v2: Some("Changed in v2".to_owned()),
        }]
    );
    assert_eq!(
        marker::read(&repo.v1.nxs()).unwrap().map(|m| m.run),
        Some(first.run.clone()),
        "the second device writes its marker"
    );

    let device = repo.device();
    let resumed = block_on(replay::resume(&device, &first.run)).unwrap();
    let moved = block_on(replay::moved(&device, &resumed.tickets)).unwrap();
    assert_eq!(
        moved["6j6v.bbbb"].fields["title"],
        Field::Text("Changed in v2".to_owned()),
        "v2's value stays"
    );
    assert_eq!(moved["6j6v.aaaa"].fields["priority"], Field::Int(1));
    assert_eq!(
        moved["k2p9.cccc"].fields["title"],
        Field::Text("Late item".to_owned())
    );
    let notes = block_on(replay::notes_by_ticket(&device, &resumed.tickets)).unwrap();
    assert!(notes["6j6v.aaaa"]
        .iter()
        .any(|n| n.body == "Also on macOS."));

    let records = block_on(replay::records(&device, &first.run)).unwrap();
    let outcome = |op: &CoreOp| {
        records
            .iter()
            .find(|r| r.origin == op.op_id)
            .unwrap_or_else(|| panic!("the late op {} has its record", op.op_id))
            .outcome
    };
    assert_eq!(outcome(&late_ops[0]), Outcome::LateConflict);
    for op in &late_ops[1..] {
        assert_ne!(outcome(op), Outcome::LateConflict, "{}", op.op_id);
    }
    // The priority, the new item's first op and the note each land; the new item's later ops
    // find its state already written by its first.
    let first_of = |target: &str| late_ops.iter().find(|op| op.target_id == target).unwrap();
    assert_eq!(outcome(&late_ops[1]), Outcome::Applied);
    assert_eq!(outcome(first_of("k2p9.cccc")), Outcome::Applied);
    let note = late_ops.iter().find(|op| op.op_type == "note_add").unwrap();
    assert_eq!(outcome(note), Outcome::Applied);
    let positions: Vec<i64> = records.iter().map(|r| r.position).collect();
    let mut unique = positions.clone();
    unique.dedup();
    assert_eq!(positions, unique, "every record has a position of its own");
    drop(device);

    let again = repo.migrate().unwrap();
    assert_eq!(again.state, State::AlreadyComplete);
}

#[test]
fn a_worktree_that_shares_the_roots_nxs_is_already_complete() {
    let repo = Repo::new("worktree", &log());
    let first = repo.migrate().unwrap();
    let root = repo.v1.root().to_path_buf();
    git(&root, &["add", "nexus-flow.toml"]);
    git(&root, &["commit", "-q", "-m", "Space"]);
    let tree = root.with_file_name(format!(
        "{}-tree",
        root.file_name().unwrap().to_string_lossy()
    ));
    let _ = std::fs::remove_dir_all(&tree);
    git(
        &root,
        &["worktree", "add", "-q", tree.to_str().unwrap(), "-b", "wt"],
    );
    std::os::unix::fs::symlink(repo.v1.nxs(), tree.join(".nxs")).unwrap();
    let mut input = repo.input();
    input.repo = tree.clone();
    input.workspace = tree.join(".nxs");
    let again = block_on(nexus_flow_migrate::run::migrate(&input)).unwrap();
    assert_eq!(again.state, State::AlreadyComplete);
    assert_eq!(again.run, first.run);
    let _ = std::fs::remove_dir_all(&tree);
}

#[test]
fn a_late_redaction_withholds_the_note_that_moved_with_its_text() {
    const TEXT: &str = "Seen on Linux.";
    let base = log();
    let note = base
        .iter()
        .find(|op| op.op_type == "note_add")
        .unwrap()
        .op_id
        .clone();
    let repo = Repo::new("late-redaction", &base);
    let first = repo.migrate().unwrap();
    let device = repo.device();
    let resumed = block_on(replay::resume(&device, &first.run)).unwrap();
    let shown = block_on(replay::note_ids(&device, &resumed.tickets, "6j6v.aaaa")).unwrap();
    let mut moved_note = None;
    for id in shown {
        if block_on(replay::note_by_id(&device, &id))
            .unwrap()
            .unwrap()
            .body
            == TEXT
        {
            moved_note = Some(id);
        }
    }
    let moved_note = moved_note.expect("the note moved with its text");
    drop(device);
    let late_ops = late(&base, |s| s.redact_note(&note, "bo"));
    insert(&repo.v1, &late_ops);
    marker::undo(&repo.v1.nxs()).unwrap();

    let caught = repo.migrate().unwrap();
    assert_eq!(caught.state, State::CaughtUp);
    assert_eq!(caught.late_conflicts, Vec::<Mismatch>::new());

    let device = repo.device();
    let withheld = block_on(replay::note_by_id(&device, &moved_note))
        .unwrap()
        .unwrap();
    assert!(withheld.deleted, "the moved note is deleted");
    assert_eq!(withheld.body, "", "its body is empty");
    let records = block_on(replay::records(&device, &first.run)).unwrap();
    let of = |origin: &str| records.iter().find(|r| r.origin == origin).unwrap();
    assert_eq!(
        of(&note).outcome,
        Outcome::Withheld,
        "its record is withheld"
    );
    assert_eq!(of(&note).payload, None);
    assert_eq!(of(&late_ops[0].op_id).outcome, Outcome::Withheld);

    // The text is nowhere in the space: no ticket, no note shown, no record holds it.
    let resumed = block_on(replay::resume(&device, &first.run)).unwrap();
    let moved = block_on(replay::moved(&device, &resumed.tickets)).unwrap();
    assert!(!format!("{moved:?}").contains(TEXT));
    let notes = block_on(replay::notes_by_ticket(&device, &resumed.tickets)).unwrap();
    assert!(!format!("{notes:?}").contains(TEXT));
    for record in &records {
        let bytes = record.payload.as_deref().map(base64url).unwrap_or_default();
        assert!(
            !String::from_utf8_lossy(&bytes).contains(TEXT),
            "the record of {} holds the text",
            record.origin
        );
    }
}

/// Decodes base64url without padding.
fn base64url(text: &str) -> Vec<u8> {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut bits = 0u32;
    let mut n = 0;
    let mut out = Vec::new();
    for c in text.bytes() {
        let v = ALPHABET.iter().position(|a| *a == c).unwrap() as u32;
        bits = bits << 6 | v;
        n += 6;
        if n >= 8 {
            n -= 8;
            out.push((bits >> n) as u8);
            bits &= (1 << n) - 1;
        }
    }
    out
}

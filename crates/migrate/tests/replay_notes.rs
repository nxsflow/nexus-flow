//! NXS-182: the move replays v1's notes as `ticketsNote` objects, with their v1 author and time
//! (RFC 0008, "What each change writes"), and withholds the text of a redacted note ("Redacted
//! notes").

mod replay_run;

use nexus_flow_core::store::Store;
use nexus_flow_store::migration::replay::{self, Outcome};
use replay_run::{base64url, block_on, holds, run, v1_ops};

#[test]
fn a_note_becomes_a_note_of_its_ticket_with_its_v1_author_and_time() {
    let mut v1 = Store::open_in_memory(1);
    v1.set_wall_clock("2025-02-01T00:00:00Z");
    v1.create_item("s1.a", "bug", "Crash on start", "ana");
    v1.set_wall_clock("2025-02-03T10:00:00Z");
    let note = v1.add_note("s1.a", "Seen on Linux too", "ben");
    let ops = v1_ops(v1.export());

    let moved = run("notes", &ops);

    assert_eq!(moved.outcome(&note), Some(Outcome::Applied));
    let notes = block_on(replay::moved_notes(&moved.opened, moved.replay.tickets())).unwrap();
    let written = &notes[&note];
    assert_eq!(written.ticket, "s1.a");
    assert_eq!(written.body, "Seen on Linux too");
    assert_eq!(written.created_by, "v1:ben");
    assert_eq!(written.created_at, "2025-02-03T10:00:00Z");
    assert!(!written.deleted);
    let records = block_on(replay::records(&moved.opened, &moved.run)).unwrap();
    let record = records.iter().find(|r| r.origin == note).unwrap();
    assert_eq!(record.kind, "task/note/note_add/body");
    assert_eq!(record.item, "s1.a");
    assert!(holds(&moved.data, b"Seen on Linux too"));
}

#[test]
fn a_note_before_its_items_first_op_waits_for_the_change_that_creates_the_ticket() {
    let mut v1 = Store::open_in_memory(1);
    v1.set_wall_clock("2025-02-01T00:00:00Z");
    v1.create_item("s1.a", "bug", "Crash on start", "ana");
    v1.set_wall_clock("2025-02-03T10:00:00Z");
    let note = v1.add_note("s1.a", "Written before the item arrived", "ben");
    let mut ops = v1_ops(v1.export());
    let at = ops.iter().position(|op| op.op_id == note).unwrap();
    let early = ops.remove(at);
    ops.insert(0, early);

    let moved = run("notes-waiting", &ops);

    assert_eq!(moved.outcome(&note), Some(Outcome::NoEffect));
    let notes = block_on(replay::moved_notes(&moved.opened, moved.replay.tickets())).unwrap();
    assert_eq!(notes[&note].ticket, "s1.a");
    assert_eq!(notes[&note].body, "Written before the item arrived");
    assert_eq!(notes[&note].created_by, "v1:ben");
    assert_eq!(notes[&note].created_at, "2025-02-03T10:00:00Z");
}

#[test]
fn a_redacted_notes_text_appears_nowhere_in_the_space() {
    let mut v1 = Store::open_in_memory(1);
    v1.set_wall_clock("2025-02-01T00:00:00Z");
    v1.create_item("s1.a", "bug", "Crash on start", "ana");
    v1.set_wall_clock("2025-02-03T10:00:00Z");
    let kept = v1.add_note("s1.a", "Kept: the fix is in the loader", "ben");
    let secret = v1.add_note("s1.a", "Call me at +49 170 5550199", "ben");
    v1.set_wall_clock("2025-02-04T09:00:00Z");
    v1.redact_note(&secret, "ana");
    let exported = v1.export();
    let payload = |id: &str| {
        let op = exported.iter().find(|op| op.op_id == id).unwrap();
        base64url(&op.canonical_bytes())
    };
    let redact = exported
        .iter()
        .find(|op| op.target_kind == "note" && op.op_type == "set")
        .unwrap()
        .op_id
        .clone();
    let ops = v1_ops(exported.clone());

    let moved = run("notes-redacted", &ops);

    assert_eq!(moved.outcome(&secret), Some(Outcome::Withheld));
    assert_eq!(moved.outcome(&redact), Some(Outcome::Withheld));
    let notes = block_on(replay::moved_notes(&moved.opened, moved.replay.tickets())).unwrap();
    let withheld = &notes[&secret];
    assert!(withheld.deleted, "a redacted note is created deleted");
    assert_eq!(withheld.body, "");
    assert_eq!(withheld.ticket, "s1.a");
    assert_eq!(withheld.created_by, "v1:ben");
    assert_eq!(withheld.created_at, "2025-02-03T10:00:00Z");
    let records = block_on(replay::records(&moved.opened, &moved.run)).unwrap();
    for op in [&secret, &redact] {
        let record = records.iter().find(|r| &r.origin == op).unwrap();
        assert_eq!(record.outcome, Outcome::Withheld);
        assert_eq!(record.item, "s1.a");
    }
    assert!(holds(&moved.data, b"Kept: the fix is in the loader"));
    assert!(holds(&moved.data, payload(&kept).as_bytes()));
    assert!(
        !holds(&moved.data, b"+49 170 5550199"),
        "the redacted text is not in the space"
    );
    assert!(
        !holds(&moved.data, payload(&secret).as_bytes()),
        "the redacted note's op is not in its record"
    );
    assert!(!holds(&moved.data, payload(&redact).as_bytes()));
}

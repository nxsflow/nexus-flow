//! NXS-182: the move replays v1's notes as `ticketsNote` objects, with their v1 author and time
//! (RFC 0008, "What each change writes"), and withholds the text of a redacted note ("Redacted
//! notes").

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Wake, Waker};
use std::thread::{self, Thread};

use nexus_flow_core::store::Store;
use nexus_flow_migrate::replay::flow::FlowReplay;
use nexus_flow_migrate::v1_reader::V1Op;
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::migration::replay::{self, Outcome, RunStart};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};

fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(thread::current())));
    let mut context = Context::from_waker(&waker);
    let mut future = pin!(future);
    loop {
        match future.as_mut().poll(&mut context) {
            Poll::Ready(output) => return output,
            Poll::Pending => thread::park(),
        }
    }
}

/// A repository with its space, opened as the device, and the directory of its local data.
fn repository(test: &str) -> (Opened, PathBuf) {
    let base = std::env::temp_dir().join(format!("nxs-migrate-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("repo")).unwrap();
    let base = base.canonicalize().unwrap();
    let path: PathBuf = base.join("data");
    let data = {
        let path = path.clone();
        DataDir::resolve(Platform::Linux, move |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
        })
        .unwrap()
    };
    let keys = || DeviceKeys::File(data.root().join("device.keys"));
    block_on(init(&base.join("repo"), &data, keys())).unwrap();
    let opened = block_on(opened::repository(&base.join("repo"), &data, keys())).unwrap();
    (opened, path)
}

/// The ops of v1's log, in v1's order.
fn v1_ops(ops: Vec<nexus_flow_core::model::Op>) -> Vec<V1Op> {
    let mut ops: Vec<V1Op> = ops
        .into_iter()
        .map(|op| V1Op {
            op_id: op.op_id,
            lamport: op.lamport,
            site: op.site,
            domain: op.domain,
            target_kind: op.target_kind,
            target_id: op.target_id,
            field: op.field,
            op_type: op.op_type,
            value: op.value,
            author: Some(op.author),
            wall_clock: Some(op.wall_clock),
            key_id: op.key_id,
            sig: op.sig,
            provenance: "own".to_owned(),
        })
        .collect();
    ops.sort_by(|a, b| (a.lamport, a.site, &a.op_id).cmp(&(b.lamport, b.site, &b.op_id)));
    ops
}

/// What a run moved.
struct Run {
    opened: Opened,
    data: PathBuf,
    run: String,
    replay: FlowReplay,
    /// Each op's outcome, by op id.
    outcomes: Vec<(String, Option<Outcome>)>,
}

impl Run {
    fn outcome(&self, op_id: &str) -> Option<Outcome> {
        self.outcomes.iter().find(|(id, _)| id == op_id).unwrap().1
    }
}

/// Replays `ops` into a new repository space.
fn run(test: &str, ops: &[V1Op]) -> Run {
    let (opened, data) = repository(test);
    let run = block_on(replay::start_run(
        &opened,
        RunStart {
            workspace: "stream".to_owned(),
            replica: "uuid ab".to_owned(),
            member: "0".repeat(64),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: ops.len() as i64,
        },
    ))
    .unwrap();
    let mut replay = FlowReplay::new(&run, ops);
    let outcomes = ops
        .iter()
        .enumerate()
        .map(|(position, op)| {
            let outcome = block_on(replay.replay(&opened, op, position as i64)).unwrap();
            (op.op_id.clone(), outcome)
        })
        .collect();
    Run {
        opened,
        data,
        run,
        replay,
        outcomes,
    }
}

/// Whether any file under `dir` holds `needle`.
fn holds(dir: &Path, needle: &[u8]) -> bool {
    std::fs::read_dir(dir).unwrap().any(|entry| {
        let path = entry.unwrap().path();
        if path.is_dir() {
            holds(&path, needle)
        } else {
            let bytes = std::fs::read(&path).unwrap_or_default();
            bytes.windows(needle.len()).any(|w| w == needle)
        }
    })
}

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

/// `bytes` in base64url without padding, as a migration record's payload holds an op.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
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

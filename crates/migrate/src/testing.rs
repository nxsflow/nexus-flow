//! A v1 workspace for the tests of the crates above the migrate crate (the seam's and `nxs`'s),
//! which link neither SQLite nor v1's crates: `.nxs/` as v1 at schema 9 leaves it, with a small
//! log of two items, an edge, a label, a note, a closed item and two memories, and a redaction of
//! that note that reaches the workspace after it moved ([`late_redaction`]), and a run whose
//! verifying failed ([`failed_verification`]). Never enabled in a build that ships.

use std::path::{Path, PathBuf};

use nexus_flow_core::model::{EdgeKind, Op};
use nexus_flow_core::store::Store;
use nexus_memory::store::MemoryStore;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::migration::replay;
use nexus_flow_store::opened;
use nexus_flow_store::space::DeviceKeys;
use rusqlite::{params, Connection};

use crate::verify;

/// v1's tables at schema 9 that the move reads.
const SCHEMA_9: &str = "
    CREATE TABLE ops(
        op_id TEXT PRIMARY KEY, lamport INTEGER NOT NULL, site INTEGER NOT NULL,
        target_kind TEXT NOT NULL, target_id TEXT NOT NULL, field TEXT NOT NULL,
        op_type TEXT NOT NULL, value TEXT, author TEXT, wall_clock TEXT,
        domain TEXT NOT NULL DEFAULT 'task', key_id TEXT, sig TEXT,
        provenance TEXT NOT NULL DEFAULT 'unsigned'
    );
    CREATE TABLE log_base(id INTEGER PRIMARY KEY CHECK(id = 1), relay_position INTEGER NOT NULL,
        clock INTEGER NOT NULL);
";

/// The small log the workspace holds.
pub fn log() -> Vec<Op> {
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
    let mut ops = flow.export();
    ops.extend(memory.export());
    ops
}

/// The log of [`other_v1_workspace`]: one item and one memory, none of them [`log`]'s.
pub fn other_log() -> Vec<Op> {
    let mut flow = Store::open_in_memory(1);
    flow.set_wall_clock("2025-03-01T00:00:00Z");
    flow.create_item("k2p9.aaaa", "chore", "Rotate the keys", "cy");
    let mut memory = MemoryStore::open_in_memory(1);
    memory.set_wall_clock("2025-03-02T00:00:00Z");
    memory.remember("deploy", "Deploys run on Tuesdays.", "cy");
    let mut ops = flow.export();
    ops.extend(memory.export());
    ops
}

/// Writes a v1 `issue-tracker` workspace bound to the stream `nxsflow-test` into `root/.nxs/`,
/// holding [`log`], and returns the `.nxs/` folder.
pub fn v1_workspace(root: &Path) -> PathBuf {
    workspace(
        root,
        "site_id = 1\nprefix = \"6j6v\"\nreplica_uuid = \"0b5d6c1e-replica\"\n",
        Some("stream_id = \"nxsflow-test\"\n"),
        &log(),
    )
}

/// Writes a second v1 `issue-tracker` workspace into `root/.nxs/`, bound to no stream and with a
/// replica of its own, holding [`other_log`], as a workspace outside a repository that moves with
/// `--from` (RFC 0008, "Workspaces outside a repository"), and returns the `.nxs/` folder.
pub fn other_v1_workspace(root: &Path) -> PathBuf {
    workspace(
        root,
        "site_id = 1\nprefix = \"k2p9\"\nreplica_uuid = \"other-replica\"\n",
        None,
        &other_log(),
    )
}

fn workspace(root: &Path, replica: &str, sync: Option<&str>, ops: &[Op]) -> PathBuf {
    let nxs = root.join(".nxs");
    std::fs::create_dir_all(&nxs).expect("create .nxs/");
    let write = |file: &str, text: &str| std::fs::write(nxs.join(file), text).expect("write");
    write("replica.toml", replica);
    write("config.toml", "[flow]\nplugin = \"issue-tracker\"\n");
    if let Some(sync) = sync {
        write("sync.toml", sync);
    }
    let conn = Connection::open(nxs.join("db.sqlite")).expect("open db.sqlite");
    conn.execute_batch(SCHEMA_9).expect("schema");
    insert(&conn, ops);
    conn.pragma_update(None, "user_version", 9)
        .expect("user_version");
    conn.pragma_update(None, "application_id", 4)
        .expect("application_id");
    drop(conn);
    nxs
}

/// Adds to the moved workspace in `root/.nxs/` a redaction of [`log`]'s note, written by a second
/// replica after the move, and takes the marker off, as a second device holds it before its own
/// run: the run then catches the redaction up. Returns the v1 id of the note.
pub fn late_redaction(root: &Path) -> String {
    let nxs = root.join(".nxs");
    crate::marker::undo(&nxs).expect("take the marker off");
    let conn = Connection::open(nxs.join("db.sqlite")).expect("open db.sqlite");
    let seen = flow_ops(&conn);
    let note = seen
        .iter()
        .find(|op| op.op_type == "note_add")
        .expect("the log holds a note")
        .op_id
        .clone();
    let mut replica = Store::open_in_memory(3);
    replica.apply(&seen);
    replica.set_wall_clock("2025-03-01T00:00:00Z");
    replica.redact_note(&note, "bo");
    let late: Vec<Op> = replica
        .export()
        .into_iter()
        .filter(|op| op.site == 3)
        .collect();
    insert(&conn, &late);
    note
}

/// The flow ops of v1's `ops` table.
fn flow_ops(conn: &Connection) -> Vec<Op> {
    let mut rows = conn
        .prepare(
            "SELECT op_id, lamport, site, domain, target_kind, target_id, field, op_type, value,
                 author, wall_clock, key_id, sig
             FROM ops WHERE domain = 'task' ORDER BY lamport, site, op_id",
        )
        .expect("prepare");
    rows.query_map([], |row| {
        Ok(Op {
            op_id: row.get(0)?,
            lamport: row.get(1)?,
            site: row.get(2)?,
            domain: row.get(3)?,
            target_kind: row.get(4)?,
            target_id: row.get(5)?,
            field: row.get(6)?,
            op_type: row.get(7)?,
            value: row.get(8)?,
            author: row.get::<_, Option<String>>(9)?.unwrap_or_default(),
            wall_clock: row.get::<_, Option<String>>(10)?.unwrap_or_default(),
            key_id: row.get(11)?,
            sig: row.get(12)?,
        })
    })
    .expect("query")
    .collect::<Result<_, _>>()
    .expect("read ops")
}

/// Inserts `ops` into v1's `ops` table.
fn insert(conn: &Connection, ops: &[Op]) {
    for op in ops {
        conn.execute(
            "INSERT INTO ops(op_id, lamport, site, domain, target_kind, target_id, field, op_type,
                 value, author, wall_clock, key_id, sig, provenance)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14)",
            params![
                op.op_id,
                op.lamport,
                op.site,
                op.domain,
                op.target_kind,
                op.target_id,
                op.field,
                op.op_type,
                op.value,
                op.author,
                op.wall_clock,
                op.key_id,
                op.sig,
                if op.sig.is_some() { "own" } else { "unsigned" },
            ],
        )
        .expect("insert op");
    }
}

/// Sets the run of the moved workspace in `root` to `verificationFailed`, as a run ends whose
/// verifying found the title of `6j6v.bbbb` changed in v2, and returns that mismatch: the next
/// `nxs migrate` and `nxs migrate --check` refuse with `verification_failed`. `data` and `keys` are
/// the device's.
pub async fn failed_verification(
    root: &Path,
    data: &DataDir,
    keys: DeviceKeys,
) -> verify::Mismatch {
    let mismatch = verify::Mismatch::new(
        verify::KIND_TICKET,
        "6j6v.bbbb",
        verify::FIELD_TITLE,
        Some("Dark mode".to_owned()),
        Some("Changed in v2".to_owned()),
    );
    let marked = crate::marker::read(&root.join(".nxs"))
        .expect("read the marker")
        .expect("the workspace has moved");
    let device = opened::repository(root, data, keys)
        .await
        .expect("open the device");
    replay::end_run(
        &device,
        &marked.run,
        "verificationFailed",
        "2026-12-08T11:00:00Z",
        Some(&verify::report(std::slice::from_ref(&mismatch))),
    )
    .await
    .expect("end the run");
    mismatch
}

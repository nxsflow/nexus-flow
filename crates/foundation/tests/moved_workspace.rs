//! A workspace v2's `nxs migrate` moved (NXS-84, RFC 0008 "The marker"): the last v1 release opens
//! it read-only for a product's reads, refuses every write and every open that writes, says why,
//! and never changes a byte of the workspace on disk.

use nxs_foundation::moved::{Moved, WriteRefused, MARKER_FILE};
use nxs_foundation::schema::{MIN_COMPATIBLE_SCHEMA_VERSION, SCHEMA_VERSION};
use nxs_foundation::store::Store;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

const SPACE: &str = "sp-moved-0123";

/// A workspace directory with one op in its log, closed again.
fn workspace() -> (tempfile::TempDir, PathBuf) {
    let dir = tempfile::tempdir().unwrap();
    let db = dir.path().join("db.sqlite");
    let mut store = Store::open(db.to_str().unwrap(), 1).unwrap();
    store.emit_unfolded(
        "demo",
        "thing",
        "t1",
        "title",
        "set",
        Some("hello".into()),
        "ann",
    );
    drop(store);
    (dir, db)
}

fn marker() -> String {
    format!(
        "# .nxs/migrated.toml, written by nxs migrate. Remove only with nxs migrate --undo.\n\
         format = 1\nspace = \"{SPACE}\"\nrun = \"run-1\"\nmigrated_at = \"2026-11-20T21:00:00Z\"\n\
         by = \"nxs 2.0.0\"\n\n[header]\nuser_version = {SCHEMA_VERSION}\n\
         application_id = {MIN_COMPATIBLE_SCHEMA_VERSION}\n"
    )
}

/// What `nxs migrate` does to the replica: the marker, and the header raised to 10.
fn move_it(dir: &Path, db: &Path) {
    std::fs::write(dir.join(MARKER_FILE), marker()).unwrap();
    raise_header(db);
}

fn raise_header(db: &Path) {
    let conn = rusqlite::Connection::open(db).unwrap();
    conn.pragma_update(None, "user_version", 10).unwrap();
    conn.pragma_update(None, "application_id", 10).unwrap();
}

/// Every file in the workspace directory, with its bytes.
fn files(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().path())
        .map(|p| {
            (
                p.file_name().unwrap().to_string_lossy().into_owned(),
                std::fs::read(&p).unwrap(),
            )
        })
        .collect()
}

#[test]
fn a_product_open_reads_a_moved_workspace_and_names_the_move() {
    let (dir, db) = workspace();
    move_it(dir.path(), &db);
    let before = files(dir.path());

    let mut store = Store::open_allowing_moved(db.to_str().unwrap(), 1).expect("opens");
    store.seal_if_moved().unwrap();
    assert_eq!(store.op_count(), 1, "the log reads as it was");
    assert_eq!(store.moved().map(|m| m.space.as_str()), Some(SPACE));
    drop(store);

    assert_eq!(
        files(dir.path()),
        before,
        "not a byte of the workspace changed"
    );
}

#[test]
fn a_write_to_a_moved_workspace_is_refused_and_says_why() {
    let (dir, db) = workspace();
    move_it(dir.path(), &db);
    let before = files(dir.path());

    let mut store = Store::open_allowing_moved(db.to_str().unwrap(), 1).unwrap();
    store.seal_if_moved().unwrap();
    let err = store
        .try_emit(
            "demo",
            "thing",
            "t2",
            "title",
            "set",
            Some("x".into()),
            "ann",
        )
        .unwrap_err()
        .to_string();
    assert!(err.contains("moved to NoCentralDB"), "{err}");
    assert!(err.contains(SPACE), "{err}");
    assert!(err.contains("nxs migrate --undo"), "{err}");
    assert!(
        store.connection().execute("DELETE FROM ops", []).is_err(),
        "a write past the store's own entries is refused too"
    );
    assert_eq!(store.op_count(), 1);
    drop(store);

    assert_eq!(
        files(dir.path()),
        before,
        "not a byte of the workspace changed"
    );
}

#[test]
fn emit_on_a_moved_workspace_panics_with_the_refusal_as_its_payload() {
    let (dir, db) = workspace();
    move_it(dir.path(), &db);

    let mut store = Store::open_allowing_moved(db.to_str().unwrap(), 1).unwrap();
    store.seal_if_moved().unwrap();
    let caught = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        store.emit_unfolded("demo", "thing", "t2", "title", "set", None, "ann");
    }))
    .unwrap_err();
    let refused = caught
        .downcast_ref::<WriteRefused>()
        .expect("the payload is the refusal, so a binary can print it alone");
    assert!(refused.0.contains(SPACE), "{}", refused.0);
}

#[test]
fn an_open_that_writes_refuses_a_moved_workspace_and_says_why() {
    let (dir, db) = workspace();
    move_it(dir.path(), &db);
    let before = files(dir.path());

    let err = Store::open(db.to_str().unwrap(), 1)
        .err()
        .expect("refused")
        .to_string();
    assert!(err.contains("moved to NoCentralDB"), "{err}");
    assert!(err.contains(SPACE), "{err}");
    assert!(err.contains("nxs migrate --undo"), "{err}");

    assert_eq!(
        files(dir.path()),
        before,
        "not a byte of the workspace changed"
    );
}

#[test]
fn a_marked_workspace_whose_header_was_not_raised_is_read_only_all_the_same() {
    let (dir, db) = workspace();
    std::fs::write(dir.path().join(MARKER_FILE), marker()).unwrap();
    let before = files(dir.path());

    let mut store = Store::open_allowing_moved(db.to_str().unwrap(), 1).unwrap();
    store.seal_if_moved().unwrap();
    assert!(store
        .try_emit("demo", "thing", "t2", "title", "set", None, "ann")
        .is_err());
    drop(store);
    assert!(Store::open(db.to_str().unwrap(), 1).is_err());

    assert_eq!(
        files(dir.path()),
        before,
        "not a byte of the workspace changed"
    );
}

#[test]
fn a_marker_this_release_cannot_read_opens_nothing() {
    let (dir, db) = workspace();
    std::fs::write(dir.path().join(MARKER_FILE), "format = 2\nspace = \"x\"\n").unwrap();
    raise_header(&db);

    let err = Store::open_allowing_moved(db.to_str().unwrap(), 1)
        .err()
        .expect("refused")
        .to_string();
    assert!(err.contains("cannot read it"), "{err}");
}

#[test]
fn a_workspace_that_did_not_move_opens_for_writing_as_before() {
    let (_dir, db) = workspace();
    let mut store = Store::open_allowing_moved(db.to_str().unwrap(), 1).unwrap();
    store.seal_if_moved().unwrap();
    assert!(store.moved().is_none());
    store.emit_unfolded("demo", "thing", "t2", "title", "set", None, "ann");
    assert_eq!(store.op_count(), 2);
}

#[test]
fn the_raised_header_without_a_marker_is_refused_as_before() {
    let (dir, db) = workspace();
    raise_header(&db);
    assert_eq!(Moved::read(dir.path()), Ok(None));
    let err = Store::open_allowing_moved(db.to_str().unwrap(), 1)
        .err()
        .expect("refused")
        .to_string();
    assert!(err.contains("upgrade nxs"), "{err}");
}

#[test]
fn a_wal_left_with_ops_in_it_is_read_and_stays_as_it_is() {
    let (dir, db) = workspace();
    {
        // A writer that left its log un-checkpointed, as a crash would: the second op is only in
        // `db.sqlite-wal`.
        let mut store = Store::open(db.to_str().unwrap(), 1).unwrap();
        store
            .connection()
            .execute_batch("PRAGMA journal_mode=WAL;")
            .unwrap();
        store
            .connection()
            .set_db_config(
                rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
                true,
            )
            .unwrap();
        store.emit_unfolded("demo", "thing", "t2", "title", "set", None, "ann");
    }
    std::fs::write(dir.path().join(MARKER_FILE), marker()).unwrap();
    assert!(dir.path().join("db.sqlite-wal").exists());
    let before = files(dir.path());

    let mut store = Store::open_allowing_moved(db.to_str().unwrap(), 1).unwrap();
    store.seal_if_moved().unwrap();
    assert_eq!(store.op_count(), 2, "the op in the WAL is read");
    drop(store);

    // The database and its log are as they were: the WAL was read, not checkpointed. The `-shm`
    // file is left out on purpose — it is SQLite's shared-memory index of the WAL, which every
    // reader of a WAL database updates, and it holds no data.
    let after = files(dir.path());
    for name in ["db.sqlite", "db.sqlite-wal"] {
        assert_eq!(after.get(name), before.get(name), "{name} changed");
    }
}

//! The substrate. `ops` is the truth; every write appends one op and dispatches it to the reducer
//! registered for its `domain`, which folds it into that domain's materialized views with a
//! keep-if-beats rule. Merge re-applies foreign ops through the same path → convergence (validated
//! by the flow crate's differential oracle). Domain-agnostic: the substrate knows op-log mechanics
//! and the reducer registry, never any product's vocabulary.

use crate::model::Op;
use crate::reducer::Reducer;
use crate::schema;
use crate::signing::{Provenance, ReplicaKey};
use rusqlite::{params, Connection, OptionalExtension};
use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// How long [`enter_wal`] goes on trying: the budget every store connection has for a lock.
const WAL_SWITCH_BUDGET: Duration = Duration::from_secs(5);
/// The pause between two tries of [`enter_wal`].
const WAL_SWITCH_RETRY: Duration = Duration::from_millis(10);

/// Switches the file behind `conn` to WAL, which lets parallel processes serialize their short write
/// transactions instead of failing with "database is locked". A file already in WAL is left as it is.
///
/// `busy_timeout` does not cover this. The switch reads the file and then upgrades that read to a
/// write, and while another connection holds the write lock SQLite answers the upgrade
/// `SQLITE_BUSY` at once: the busy handler is only consulted when no transaction is open
/// (`sqlite3BtreeBeginTrans`). Every [`Store::open`] holds that lock for a moment in
/// `schema::migrate`, so two connections opening a new file meet here (6j6v.nmn6). Hence the retry.
pub fn enter_wal(conn: &Connection) -> rusqlite::Result<()> {
    enter_wal_within(conn, WAL_SWITCH_BUDGET, || {
        std::thread::sleep(WAL_SWITCH_RETRY)
    })
}

/// [`enter_wal`] with its budget and its pause given, so a test can end the wait from inside it.
fn enter_wal_within(
    conn: &Connection,
    budget: Duration,
    mut pause: impl FnMut(),
) -> rusqlite::Result<()> {
    let deadline = Instant::now() + budget;
    loop {
        match conn.execute_batch("PRAGMA journal_mode=WAL;") {
            Err(e)
                if e.sqlite_error_code() == Some(rusqlite::ErrorCode::DatabaseBusy)
                    && Instant::now() < deadline =>
            {
                pause()
            }
            other => return other,
        }
    }
}

/// How a single op was taken into the log by [`Store::ingest`].
enum Ingest {
    /// New op, a reducer folded it into the views.
    Folded,
    /// New op, no reducer for its domain (or none that folds its shape) → persisted UNFOLDED
    /// (forward-compat, §7).
    Deferred,
    /// Op already in the log → no-op (idempotent union).
    AlreadySeen,
    /// The op's `(lamport, site)` coordinate is already held by a DIFFERENT op, so the log refused
    /// it (6j6v.fc5p) — see [`schema::ensure_op_coordinate_index`]. On [`Store::apply`] it means a
    /// received op claims a coordinate one of this replica's OWN ops holds: two replicas share a
    /// `site_id`, or the op is forged. A coordinate only received ops hold is history and is never
    /// refused (6j6v.htz7). On the local path it means a RECEIVED op claims this replica's
    /// site on the very number the clock hands out next, above
    /// [`CLOCK_CEILING`](crate::model::CLOCK_CEILING) (6j6v.m19v); the local write then steps over
    /// it rather than losing the write — see `build_and_ingest`.
    Collided,
}

/// Switched on for every connection a store opens (review of PR #487, Integrity #6): an
/// `INSERT OR REPLACE` removes the row it replaces WITHOUT firing a delete trigger unless recursive
/// triggers are on — which would let a replace delete an op past the append-only guard
/// (`schema::ensure_append_only_guard`). A per-connection setting, so it cannot live in the schema.
const RECURSIVE_TRIGGERS: &str = "PRAGMA recursive_triggers = ON;";

/// The op-log substrate: the `ops` table + a reducer registry. Product views live in the reducers'
/// own tables, refreshed through [`Store::apply`]'s fold dispatch.
pub struct Store {
    conn: Connection,
    site: i64,
    clock: i64,
    /// The wall-clock timestamp stamped onto subsequently emitted LOCAL ops (see
    /// [`set_wall_clock`](Store::set_wall_clock)). Empty by default — display-only, never
    /// load-bearing for ordering.
    wall_clock: String,
    /// The reducer registry (spec §4.2): one reducer per domain, dispatched by `op.domain`.
    /// Empty by default — a product [`register_reducer`](Store::register_reducer)s its own.
    reducers: Vec<Box<dyn Reducer>>,
    /// The `view_watermarks.store_id` this store advances as it folds (aye.36). `None` for a raw
    /// substrate store (it tracks no product views); a product binds it at open via
    /// [`refold_if_behind`](Store::refold_if_behind) so every subsequent fold keeps the watermark
    /// current.
    views_key: Option<String>,
    /// Sibling of the db file (`<dir>/last-write`), touched on drop when this store emitted at
    /// least one LOCAL op. A neutral "this replica wrote at T" marker: the substrate knows
    /// nothing about sync, the sync daemon is merely its only consumer today. `None` for
    /// in-memory stores.
    write_marker: Option<PathBuf>,
    /// Whether this store originated a local op — gates the marker touch, so a read-only or
    /// pull-only process leaves no trace.
    emitted_local: bool,
    /// The schema version this database was stamped at **before** this open migrated it
    /// ([`migrated_from`](Store::migrated_from)).
    migrated_from: i64,
    /// This replica's signing key (6j6v.pzkb): every op [`emit`](Store::emit) appends is signed
    /// with it. Opened beside the db file, so every writer of one workspace signs with one key; an
    /// in-memory store gets one of its own.
    key: ReplicaKey,
    /// The move this workspace's marker records, when it moved to NoCentralDB (NXS-84): the store
    /// then holds an in-memory copy of the database, and the file is never written.
    moved: Option<crate::moved::Moved>,
    /// Whether [`seal_if_moved`](Store::seal_if_moved) closed the copy to every write.
    sealed: bool,
}

impl Store {
    pub fn open_in_memory(site: i64) -> Store {
        let conn = Connection::open_in_memory().expect("open sqlite");
        conn.execute_batch(RECURSIVE_TRIGGERS)
            .expect("recursive triggers");
        schema::apply(&conn);
        schema::migrate(&conn).expect("migrate");
        let key = ReplicaKey::generate();
        crate::trust::seat_replica(&conn, site, key.key_id()).expect("seat the replica key");
        // A fresh in-memory DB is Current by construction; assert the skew gate agrees so this
        // open path is held to the same policy as `open` (spec §4.3).
        debug_assert!(matches!(
            schema::assess_open(&conn).expect("assess"),
            schema::SchemaCompat::Current
        ));
        Store {
            conn,
            site,
            clock: 0,
            wall_clock: String::new(),
            reducers: Vec::new(),
            views_key: None,
            write_marker: None,
            emitted_local: false,
            // A fresh in-memory db really was at 0 before `migrate` ran above. Reporting that
            // rather than [`schema::SCHEMA_VERSION`] keeps the field a fact about the FILE instead
            // of a hint about what the caller should do — and it costs a consumer nothing, because
            // an empty log makes the refold it might trigger a no-op.
            migrated_from: 0,
            key,
            moved: None,
            sealed: false,
        }
    }

    /// File-backed store (opens the same shape across process runs). Fallible: a missing-parent
    /// path, a corrupt file, or a non-sqlite file returns the sqlite error so callers can surface
    /// a handled error instead of panicking.
    ///
    /// **A workspace that moved to NoCentralDB is refused** (NXS-84), with the move named: every
    /// caller of this open may write, and v2 owns the workspace now. A product store, which may
    /// only read, opens it with [`open_allowing_moved`](Store::open_allowing_moved).
    pub fn open(path: &str, site: i64) -> rusqlite::Result<Store> {
        if let Some(moved) = moved_marker(path)? {
            return Err(refused(rusqlite::ffi::SQLITE_ERROR, moved.open_refusal()));
        }
        let conn = Connection::open(path)?;
        // Wait-on-lock rather than fail instantly with "database is locked" when another opener
        // momentarily holds the WAL writer — e.g. the nexflow.it app, or the MCP server's own
        // auto-init materializing the substrate on the SHARED App-Data-Home board (#76u.7). Every
        // open goes through here, the substrate path (`ensure_substrate_db`) and the products', so
        // it is set at the root, for all of them. It does not cover the switch to WAL: [`enter_wal`].
        conn.execute_batch("PRAGMA busy_timeout=5000;")?;
        conn.execute_batch(RECURSIVE_TRIGGERS)?;
        // Skew gate (spec §4.3): classify the (possibly foreign-stamped) file BEFORE touching it.
        // A newer nxs that raised the compatibility floor above us → fail-loud: refuse to open,
        // no schema apply, no migrate, no clock recovery, no writes. `assess_open` reads only the
        // header pragmas — no tables needed — so this runs ahead of `try_apply` and the refusal
        // path is provably zero-write even for a FOREIGN sqlite file.
        if let Some(msg) = schema::assess_open(&conn)?.refusal() {
            return Err(rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_ERROR),
                Some(msg),
            ));
        }
        schema::try_apply(&conn)?;
        // Read the stamp BEFORE migrating: this is the only moment it is knowable, and a product
        // whose view gained a column in one of the steps below needs it to decide between a cheap
        // `refold_if_behind` and an unconditional [`force_refold`] (nxf 6j6v.xbnh, review of PR
        // #381). See [`migrated_from`](Store::migrated_from) for why the distinction matters.
        let migrated_from = schema::schema_version(&conn)?;
        schema::migrate(&conn)?;
        // The replica key lives beside the db (6j6v.pzkb): whoever opens this file signs with it.
        let dir = Path::new(path).parent().unwrap_or(Path::new("."));
        let key = ReplicaKey::load_or_create(dir).map_err(|e| {
            rusqlite::Error::SqliteFailure(
                rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_CANTOPEN),
                Some(format!("opening this replica's signing key: {e}")),
            )
        })?;
        crate::trust::seat_replica(&conn, site, key.key_id())?;
        // The opening seed of the Lamport clock. It used to be the ONLY time this handle looked at
        // the log's high-water mark, which is what 6j6v.fc5p was: a sibling process writing to the
        // same file was never observed again. Every local write now re-reads it under the write
        // lock ([`refresh_clock`](Self::refresh_clock)), so this is the starting value a read-only
        // handle reports through [`clock`](Self::clock) rather than the basis of any mint.
        let clock = high_water_mark(&conn)?;
        Ok(Store {
            conn,
            site,
            clock,
            wall_clock: String::new(),
            reducers: Vec::new(),
            views_key: None,
            write_marker: Path::new(path).parent().map(|p| p.join("last-write")),
            emitted_local: false,
            migrated_from,
            key,
            moved: None,
            sealed: false,
        })
    }

    /// [`open`](Store::open), except that a workspace v2's `nxs migrate` moved to NoCentralDB
    /// opens READ-ONLY instead of being refused (NXS-84, RFC 0008 "The marker"), so its board, its
    /// memories and its chat threads can still be read with v1.
    ///
    /// The database is copied into memory from a connection that cannot write (`query_only`, no
    /// checkpoint on close), and the copy is opened the ordinary way: the header the move raised is
    /// set back to the values its marker recorded, and a product's open-time steps (its view DDL, a
    /// refold of views a sync pull left behind) run on the copy. The file and the directory are
    /// never written — not even the replica key, which is a throwaway one. The product then calls
    /// [`seal_if_moved`](Store::seal_if_moved), after which every write is refused, saying why.
    /// The notice goes to the sink the binary set ([`crate::moved::set_notice_sink`]).
    pub fn open_allowing_moved(path: &str, site: i64) -> rusqlite::Result<Store> {
        match moved_marker(path)? {
            None => Store::open(path, site),
            Some(moved) => Store::open_moved(path, site, moved),
        }
    }

    fn open_moved(path: &str, site: i64, moved: crate::moved::Moved) -> rusqlite::Result<Store> {
        let mut conn = Connection::open_in_memory()?;
        {
            let source = read_only_connection(path)?;
            rusqlite::backup::Backup::new(&source, &mut conn)?.run_to_completion(
                std::os::raw::c_int::MAX,
                WAL_SWITCH_RETRY,
                None,
            )?;
        }
        conn.execute_batch(RECURSIVE_TRIGGERS)?;
        if let Some(header) = moved.header {
            conn.pragma_update(None, "user_version", header.user_version)?;
            conn.pragma_update(None, "application_id", header.application_id)?;
        }
        // The copy holds the header from before the move: one a newer v1 wrote is refused here as
        // it would have been before the move, with the move named beside it.
        if let Some(msg) = schema::assess_open(&conn)?.refusal() {
            return Err(refused(
                rusqlite::ffi::SQLITE_ERROR,
                format!("{msg} ({})", moved.notice()),
            ));
        }
        schema::try_apply(&conn)?;
        let migrated_from = schema::schema_version(&conn)?;
        schema::migrate(&conn)?;
        let key = ReplicaKey::generate();
        crate::trust::seat_replica(&conn, site, key.key_id())?;
        let clock = high_water_mark(&conn)?;
        crate::moved::announce(&moved);
        Ok(Store {
            conn,
            site,
            clock,
            wall_clock: String::new(),
            reducers: Vec::new(),
            views_key: None,
            write_marker: None,
            emitted_local: false,
            migrated_from,
            key,
            moved: Some(moved),
            sealed: false,
        })
    }

    /// Close a moved workspace's copy to every write (NXS-84): a product calls this at the end of
    /// its open, once its own open-time steps have run on the copy. From here on the store's write
    /// entries refuse with the move named, and any other write through its connection fails as a
    /// write to a read-only database. A no-op for a workspace that did not move.
    pub fn seal_if_moved(&mut self) -> rusqlite::Result<()> {
        if self.moved.is_some() && !self.sealed {
            self.conn.execute_batch("PRAGMA query_only = ON;")?;
            self.sealed = true;
        }
        Ok(())
    }

    /// The move this workspace's marker records, when the store opened a workspace that moved to
    /// NoCentralDB (NXS-84).
    pub fn moved(&self) -> Option<&crate::moved::Moved> {
        self.moved.as_ref()
    }

    /// The refusal of a write to a sealed copy, if this store is one.
    fn write_refused(&self) -> Option<String> {
        match (&self.moved, self.sealed) {
            (Some(moved), true) => Some(moved.write_refusal()),
            _ => None,
        }
    }

    /// Panic for a local write that returned `e`: with the [`WriteRefused`](crate::moved::WriteRefused)
    /// payload when the workspace moved, so a binary prints the refusal alone; otherwise as before.
    fn panic_on_write(&self, e: &rusqlite::Error) -> ! {
        match self.write_refused() {
            Some(msg) => std::panic::panic_any(crate::moved::WriteRefused(msg)),
            None => panic!("{}", lock_not_taken(e)),
        }
    }

    /// The schema version this database carried **before** this open migrated it — `0` for a file
    /// that had never been stamped, and equal to [`schema::SCHEMA_VERSION`] for the steady-state
    /// reopen that migrated nothing.
    ///
    /// **What it is for, and why a product cannot compute it itself** (nxf 6j6v.xbnh, review of
    /// PR #381). A migration step that adds a COLUMN to a product view retroactively makes a class
    /// of op foldable that this database's earlier binary stored-don't-folded (§7) — and the
    /// watermark has long since advanced past those ops, so [`refold_if_behind`](Store::refold_if_behind)
    /// will never revisit them. Only an unconditional [`force_refold`](Store::force_refold) brings
    /// them back, and a product must know whether THIS open is the one that crossed that line.
    ///
    /// It cannot work that out after the fact: `open` migrates before it hands the connection over,
    /// so by the time a product inspects its own view the column is already there and the upgrade
    /// is invisible. flow and chat sidestep this because the tables they gate on
    /// (`custom_fields`, the pre-M2 `threads` shape) are created by their OWN view DDL, which runs
    /// after the migration and can therefore see the before-state; memory's `introduction` column
    /// is added by the foundation step itself, which is exactly the case that has no such tell.
    pub fn migrated_from(&self) -> i64 {
        self.migrated_from
    }

    /// Register a [`Reducer`] for its domain (spec §4.2). A product registers its own reducer over
    /// the substrate store it holds; the substrate ships none.
    pub fn register_reducer(&mut self, reducer: Box<dyn Reducer>) {
        self.reducers.push(reducer);
    }

    /// The reducer that folds `op`, if any: the one registered for its domain, when it folds this
    /// shape. An op whose domain has no reducer, or whose shape that reducer cannot fold, is
    /// stored-not-folded (§7) — the substrate never invents a fold for an unknown domain. So is an
    /// op past [`MAX_LAMPORT`](crate::model::MAX_LAMPORT) (6j6v.m19v), whatever its shape: every
    /// fold dispatch — the one at ingest and the one in [`refold`](Self::refold) — asks here.
    fn folder_for(&self, op: &Op) -> Option<&dyn Reducer> {
        crate::reducer::folder_for(self.reducers.iter().map(Box::as_ref), op)
    }

    /// Set the wall-clock timestamp stamped onto subsequently emitted LOCAL ops. The op's
    /// `wall_clock` is **display-only** — history/attribution, never ordering, which is the
    /// Lamport/site pair. It defaults to blank and stays blank until a consumer with an explicit
    /// reference time sets it. Foreign ops merged via [`apply`](Store::apply) keep their own
    /// `wall_clock` untouched — this only affects ops this replica *originates*.
    pub fn set_wall_clock(&mut self, now: &str) {
        self.wall_clock = now.to_string();
    }

    pub fn connection(&self) -> &Connection {
        &self.conn
    }

    /// The store's own connection, mutably — for a test that installs a SQLite hook on it
    /// (authorizer, update/commit hook, busy handler). rusqlite takes `&mut Connection` for every
    /// hook since 0.38, because a hook may only be registered on the connection that owns the
    /// handle. Not part of any contract.
    #[doc(hidden)]
    pub fn connection_mut(&mut self) -> &mut Connection {
        &mut self.conn
    }

    /// This replica's site id — the second half of every `(lamport, site)` coordinate it writes,
    /// so a reader can tell which of a register's winning ops THIS replica wrote.
    pub fn site(&self) -> i64 {
        self.site
    }

    /// The current Lamport clock (the highest lamport this replica has emitted/observed). Exposed
    /// for the flow crate's tests, which assert op-emission advances it.
    pub fn clock(&self) -> i64 {
        self.clock
    }

    /// The next local Lamport number. Checked, never wrapping (6j6v.m19v): the clock only ever
    /// takes numbers within [`MAX_LAMPORT`](crate::model::MAX_LAMPORT), so reaching `i64::MAX` from
    /// here would take `2^62` local writes — unreachable, which is why there is no test that gets
    /// here. It is the backstop behind that bound: a wrap would make every later local write lose
    /// every compare, silently, so a broken bound has to be loud instead.
    fn tick(&mut self) -> i64 {
        self.clock = self
            .clock
            .checked_add(1)
            .expect("the Lamport clock overflowed — no clock may leave MAX_LAMPORT's range");
        self.clock
    }

    /// Re-read the log's high-water mark into this handle's clock (6j6v.fc5p).
    ///
    /// The clock used to be seeded ONCE, at [`open`](Self::open), and afterwards moved only by this
    /// handle's own [`tick`](Self::tick) and by foreign ops passed through [`apply`](Self::apply).
    /// Neither observes a SIBLING PROCESS writing to the same file — and that is the ordinary shape
    /// this platform ships in: several agents in one workspace, a long-lived `Engine` handle beside
    /// short-lived `nxc`/`nxf` subprocesses, all on one `.nxs/db.sqlite` in WAL mode precisely so
    /// they can. Two such writers seeded at the same value mint the SAME `(lamport, site)` — same
    /// device, so the same site — and a register's keep-if-beats (strict `>`) then drops the second
    /// one without a word: exit 0, no error, the board still showing the old value.
    ///
    /// So the clock is refreshed **at emit** rather than only at open. That closes the same-replica
    /// axis inside the substrate with no change to the synced payload, and it is what makes
    /// [`schema::ensure_op_coordinate_index`]'s uniqueness a net rather than a tripwire.
    ///
    /// **Correct only under the write lock.** The caller must already hold `BEGIN IMMEDIATE`:
    /// read-then-write without it is the classic lost update — a sibling can commit between the
    /// `MAX` and the `INSERT`, and both writers still land on the same number.
    ///
    /// The read is a `MAX` on the leading column of `ops_lamport_site`, so it is an index lookup
    /// per local op, not the table scan it would be without that index — the two halves of this fix
    /// pay for each other.
    fn refresh_clock(&mut self) {
        let observed = high_water_mark(&self.conn).unwrap();
        if observed > self.clock {
            self.clock = observed;
        }
    }

    /// This replica's key id — `ed25519:<base64url public key>`, the string another replica puts on
    /// its trust list to believe this one (6j6v.pzkb).
    pub fn key_id(&self) -> &str {
        self.key.key_id()
    }

    /// This replica's signature over a snapshot's `digest` (6j6v.0cfa): `(key_id, sig)`. The key is
    /// the replica's own — the one in `.nxs/signing.key` beside the db, so a host that places a
    /// stable key file there before the first open signs every snapshot with that key.
    pub fn sign_snapshot(&self, digest: &[u8; 32]) -> (String, String) {
        (
            self.key.key_id().to_string(),
            self.key.sign_snapshot(digest),
        )
    }

    /// Build + persist + materialize one LOCAL op in `domain`. Public so a product's write layer
    /// appends its domain's ops through the substrate (flow passes its `task` domain). Returns the
    /// minted op id.
    #[allow(clippy::too_many_arguments)]
    pub fn emit(
        &mut self,
        domain: &str,
        target_kind: &str,
        target_id: &str,
        field: &str,
        op_type: &str,
        value: Option<String>,
        author: &str,
    ) -> String {
        self.try_emit(
            domain,
            target_kind,
            target_id,
            field,
            op_type,
            value,
            author,
        )
        .unwrap_or_else(|e| self.panic_on_write(&e))
    }

    /// [`emit`](Self::emit), with the write lock's refusal handed back instead of a panic (nxf
    /// 6j6v.3eqa). The one failure it returns is `BEGIN IMMEDIATE` not getting the lock within the
    /// connection's busy timeout — "database is locked" — and NOTHING is written then, so the caller
    /// may simply write again. Measured on 2026-10-25: `nxc send` panicked on exactly that while a
    /// build held the board, and left a thread behind with no message in it.
    #[allow(clippy::too_many_arguments)]
    pub fn try_emit(
        &mut self,
        domain: &str,
        target_kind: &str,
        target_id: &str,
        field: &str,
        op_type: &str,
        value: Option<String>,
        author: &str,
    ) -> rusqlite::Result<String> {
        let (op_id, ingest) = self.build_and_ingest(
            domain,
            target_kind,
            Target::Given(target_id),
            field,
            op_type,
            value,
            author,
        )?;
        debug_assert!(
            matches!(ingest, Ingest::Folded),
            "emit must only build fresh, foldable ops (is the domain's reducer registered?)"
        );
        Ok(op_id)
    }

    /// [`emit`](Self::emit) an op whose `target_id` is minted FROM the op's own id: `prefix`
    /// followed by the op id (6j6v.vvw6). Returns that target id.
    ///
    /// What makes an id the op's own rather than a name any op can claim: another op claiming it
    /// has another op id, so a reducer can tell the op an id was minted from ([`Op::owns_target`])
    /// from every other claimant and let the first keep it whatever coordinate the others bring.
    /// A chat message id is minted this way.
    ///
    /// [`Op::owns_target`]: crate::model::Op::owns_target
    #[allow(clippy::too_many_arguments)]
    pub fn emit_owned(
        &mut self,
        domain: &str,
        target_kind: &str,
        prefix: &str,
        field: &str,
        op_type: &str,
        value: Option<String>,
        author: &str,
    ) -> String {
        self.try_emit_owned(domain, target_kind, prefix, field, op_type, value, author)
            .unwrap_or_else(|e| self.panic_on_write(&e))
    }

    /// [`emit_owned`](Self::emit_owned), with the write lock's refusal handed back instead of a
    /// panic — see [`try_emit`](Self::try_emit).
    #[allow(clippy::too_many_arguments)]
    pub fn try_emit_owned(
        &mut self,
        domain: &str,
        target_kind: &str,
        prefix: &str,
        field: &str,
        op_type: &str,
        value: Option<String>,
        author: &str,
    ) -> rusqlite::Result<String> {
        let (op_id, ingest) = self.build_and_ingest(
            domain,
            target_kind,
            Target::Owned(prefix),
            field,
            op_type,
            value,
            author,
        )?;
        debug_assert!(
            matches!(ingest, Ingest::Folded),
            "emit_owned must only build fresh, foldable ops (is the domain's reducer registered?)"
        );
        Ok(format!("{prefix}{op_id}"))
    }

    /// Build + persist one LOCAL op that this build deliberately does **not** fold into any view —
    /// store-don't-fold (§7) on purpose rather than by accident.
    ///
    /// The distinction [`emit`](Self::emit) cannot make: its assert exists to catch a product
    /// writing through an unregistered reducer, and it is right to be loud about that. But a durable
    /// fact that must ride the sync wire while materializing NOTHING is a legitimate shape — the
    /// judging migration's once-per-stream mark (nxf 6j6v.9yaj) is one: every device on the stream
    /// has to see that the run happened, and no reader may ever see it as a row. Writing it through
    /// `emit` would trip the assert; relaxing that assert would blind the case it was built for.
    ///
    /// So this is the same write with the **mirror** assert: the op must be one no registered reducer
    /// folds. A caller that reaches for this and then teaches a reducer to fold that shape fails here
    /// instead of silently growing a view row nobody expects.
    #[allow(clippy::too_many_arguments)]
    pub fn emit_unfolded(
        &mut self,
        domain: &str,
        target_kind: &str,
        target_id: &str,
        field: &str,
        op_type: &str,
        value: Option<String>,
        author: &str,
    ) -> String {
        let (op_id, ingest) = self
            .build_and_ingest(
                domain,
                target_kind,
                Target::Given(target_id),
                field,
                op_type,
                value,
                author,
            )
            .unwrap_or_else(|e| self.panic_on_write(&e));
        debug_assert!(
            matches!(ingest, Ingest::Deferred),
            "emit_unfolded must build an op no registered reducer folds — this one materialized"
        );
        op_id
    }

    /// The shared body of the two local-write entries: mint the op, mark this store as an originator,
    /// ingest it, and report what happened. Ingestion runs in EVERY build profile — the side effect
    /// must not live inside a `debug_assert!`, which the compiler strips from release (that bug once
    /// made release binaries silently drop all writes); only the two callers' expectations are
    /// asserted.
    #[allow(clippy::too_many_arguments)]
    fn build_and_ingest(
        &mut self,
        domain: &str,
        target_kind: &str,
        target: Target<'_>,
        field: &str,
        op_type: &str,
        value: Option<String>,
        author: &str,
    ) -> rusqlite::Result<(String, Ingest)> {
        // Forward-compat invariant 1 (6j6v.xsf3): author identity is stamped on EVERY op at
        // append. A blank author is not a small blemish — it is the one defect this log cannot
        // repair, because attribution on an append-only history can never be backfilled, and the
        // E4 auth slice (6j6v.6aza) authenticates exactly this field. A hard `assert!` (not
        // `debug_assert!`) so release binaries hold the line too; the same class as
        // `create_item`'s SEP-in-id guard. Callers resolve the identity through
        // `model::resolve_author`, which makes a set-but-empty `$USER`/`*_ACTOR` unreachable
        // here — so tripping this is a programming error, not a user's environment.
        //
        // "Blank" is `model::is_attributable`'s definition, shared with the embedder-facing
        // `validate_author` and with the reducers that fold an author into an identity column: an
        // author made only of characters that render as nothing (a zero-width space, a BOM) names
        // no one either, and `str::trim` does not strip them.
        assert!(
            crate::model::is_attributable(author),
            "op author must not be blank (domain={domain}, target_kind={target_kind}, field={field})"
        );
        // The write lock is taken HERE, not inside `ingest_in_txn`, because the lamport is minted
        // from a read of the log (6j6v.fc5p): `refresh_clock` + `tick` + the INSERT have to be one
        // indivisible step, or a sibling process commits in between and both mint the same
        // coordinate — the very lost update this exists to close. IMMEDIATE for the same reason
        // `migrate` uses it: a DEFERRED transaction takes the write lock only at its first WRITE,
        // by which time the `MAX` it read may be stale.
        //
        // **The one refusal handed back** (nxf 6j6v.3eqa): the lock not taken within the busy
        // timeout. Nothing has been written at this point, so the caller may write again.
        //
        // **And a workspace that moved to NoCentralDB** (NXS-84): refused before anything is read,
        // with the move named.
        if let Some(msg) = self.write_refused() {
            return Err(refused(rusqlite::ffi::SQLITE_READONLY, msg));
        }
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        self.refresh_clock();
        let op_id = ulid::Ulid::new().to_string();
        let target_id = match target {
            Target::Given(id) => id.to_string(),
            Target::Owned(prefix) => format!("{prefix}{op_id}"),
        };
        let mut op = Op {
            op_id,
            lamport: 0,
            site: self.site,
            domain: domain.to_string(),
            target_kind: target_kind.to_string(),
            target_id,
            field: field.to_string(),
            op_type: op_type.to_string(),
            value,
            author: author.to_string(),
            // Display-only timestamp: blank unless a consumer set an explicit `now` via
            // `set_wall_clock`. Never load-bearing for ordering (Lamport/site).
            wall_clock: self.wall_clock.clone(),
            key_id: None,
            sig: None,
        };
        let op_id = op.op_id.clone();
        // Gate the drop-time marker touch: this store originated a local op, as opposed to only
        // ever merging foreign ops via `apply` (a pull), which must never set it (loop-freedom).
        self.emitted_local = true;
        // Mint the coordinate, sign the op, append it — and step over a coordinate somebody else
        // already holds. `refresh_clock` just read the high-water mark under this write lock, so
        // no op THIS replica wrote can sit above it (6j6v.fc5p). A RECEIVED op can, since the clock
        // stops following received ops at `CLOCK_CEILING` (6j6v.m19v): one that claims this
        // replica's site on a number above the ceiling squats the very coordinate `tick` hands out
        // next. The log refuses the collision (the unique `(lamport, site)` index), and the clock
        // jumps past the whole squatted run in ONE query ([`first_free_coordinate`]) rather than
        // one number per attempt — a writer who can reach the relay can plant any number of such
        // ops, and a retry per op would hold this exclusive lock for as long as they liked (review
        // of PR #489, Integrity #1). So the second attempt is free by construction, and that is
        // asserted rather than hoped: a third attempt would mean the jump is wrong. Never on an
        // honest log, where the first attempt is always free.
        let mut attempts = 0;
        let ingest = loop {
            attempts += 1;
            op.lamport = self.tick();
            self.key.seal(&mut op);
            match self.ingest_in_txn(&op, Provenance::Own) {
                Ingest::Collided => {
                    assert!(
                        attempts < 2,
                        "local op collided again at (lamport={}, site={}) right after the jump to \
                         the first free coordinate — the jump is wrong",
                        op.lamport,
                        self.site
                    );
                    self.clock =
                        first_free_coordinate(&self.conn, self.site, op.lamport).unwrap() - 1;
                }
                taken => break taken,
            }
        };
        self.conn.execute_batch("COMMIT").unwrap();
        Ok((op_id, ingest))
    }

    /// [`ingest_in_txn`](Self::ingest_in_txn) with its own `BEGIN IMMEDIATE`/`COMMIT` around it —
    /// the entry for a FOREIGN op, whose coordinate arrives already minted. The local path opens
    /// its own transaction earlier (in [`build_and_ingest`](Self::build_and_ingest), so the clock
    /// read that mints the coordinate is inside it) and calls the inner form directly. Raw
    /// transaction control (not rusqlite's `Transaction` guard) because the guard borrows the
    /// connection.
    fn ingest(&mut self, op: &Op, provenance: Provenance) -> Ingest {
        self.conn.execute_batch("BEGIN IMMEDIATE").unwrap();
        let ingest = self.ingest_in_txn(op, provenance);
        self.conn.execute_batch("COMMIT").unwrap();
        ingest
    }

    /// Persist an op to the log (idempotent union) and, if a registered reducer folds its shape,
    /// fold it into the views. Unknown / malformed shapes are kept in the log UNFOLDED
    /// (`Ingest::Deferred`) rather than dropped, so a newer peer's op is never lost and `refold`
    /// can resurface it later (§7). **The caller holds the write transaction** — see [`ingest`].
    ///
    /// `provenance` is this replica's verdict on where the op came from (6j6v.pzkb), recorded with
    /// it and never taken from anything the op carries. An op already in the log keeps the verdict
    /// it was first recorded with: a re-delivery changes nothing, its verdict included.
    fn ingest_in_txn(&mut self, op: &Op, provenance: Provenance) -> Ingest {
        let own = provenance == Provenance::Own;
        // On a log whose coordinate index is degraded (it holds a historical same-site collision,
        // see [`schema::ensure_op_coordinate_index`]) nothing refuses a coordinate any more, so the
        // two refusals that must survive it are asked for here (6j6v.htz7): a local op on a
        // coordinate anyone holds — the step-over of 6j6v.m19v rests on it — and a received op on
        // a coordinate one of this replica's OWN ops holds, which is a shared site or a forgery,
        // never history. Two index lookups, and only on such a log.
        if !self.coordinate_index_unique() && coordinate_refused(&self.conn, op, own) {
            return Ingest::Collided;
        }
        if insert_op(&self.conn, op, provenance) == 0 {
            // `OR IGNORE` skips a row for EITHER uniqueness constraint on the log, and the two mean
            // opposite things (6j6v.fc5p): the primary key means "this exact op is already here",
            // the honest no-op of an idempotent union; `ops_lamport_site` means "a DIFFERENT op
            // already holds this coordinate". Telling them apart is what keeps the second from
            // being reported as the first. One keyed lookup, and only on the path that already
            // decided not to fold.
            let known: bool = self
                .conn
                .query_row("SELECT 1 FROM ops WHERE op_id=?1", [&op.op_id], |_| Ok(()))
                .optional()
                .unwrap()
                .is_some();
            if known {
                return Ingest::AlreadySeen;
            }
            if coordinate_refused(&self.conn, op, own) {
                return Ingest::Collided;
            }
            // A RECEIVED op on a coordinate only other received ops hold: a collision in its
            // origin's own history, written before 6j6v.fc5p made a replica mint past a taken
            // coordinate (6j6v.htz7). The origin keeps both ops, so this replica keeps both too —
            // refusing one would show a different board than the source, for good, since the log
            // is append-only and the relay will not deliver the op again. The index takes the
            // shape such a log calls for, as it does on the source and on an image's load.
            degrade_coordinate_index(&self.conn).unwrap();
            let inserted = insert_op(&self.conn, op, provenance);
            assert_eq!(inserted, 1, "a degraded coordinate index refuses nothing");
        }
        // Capture the op's rowid NOW, before the fold runs its own INSERTs into the views (which
        // would move `last_insert_rowid`). This is the snapshot boundary the watermark tracks.
        let op_rowid = self.conn.last_insert_rowid();
        // Dispatch to the reducer registered for this op's domain (§4.2). An op whose domain has
        // no reducer, or whose shape that reducer cannot fold, is stored-not-folded (§7).
        let folded = match self.folder_for(op) {
            Some(r) => {
                fold(&self.conn, r, op);
                true
            }
            None => false,
        };
        // Advance this store's folded-through watermark to the op just taken in — folded or
        // deferred alike: from THIS store's standpoint the log is processed through here (a
        // deferred op of a foreign domain is one it will never fold; a sibling store with its own
        // views_key tracks its own progress). Keeps the single-device reopen O(1) — no refold
        // (aye.36). Its revision's mark moves only across ops this revision folded (6j6v.y3r4).
        self.advance_watermark_after(op_rowid);
        if folded {
            Ingest::Folded
        } else {
            Ingest::Deferred
        }
    }

    /// Whether the coordinate index is UNIQUE — false once the log holds a historical same-site
    /// collision ([`schema::ensure_op_coordinate_index`]). Read from the schema on every ask, so a
    /// sibling process that degraded it is seen.
    fn coordinate_index_unique(&self) -> bool {
        self.conn
            .query_row(
                "SELECT \"unique\" FROM pragma_index_list('ops') WHERE name = 'ops_lamport_site'",
                [],
                |r| r.get::<_, i64>(0),
            )
            .optional()
            .unwrap()
            == Some(1)
    }

    pub fn op_count(&self) -> i64 {
        self.conn
            .query_row("SELECT COUNT(*) FROM ops", [], |r| r.get(0))
            .unwrap()
    }

    /// SQLite's `PRAGMA data_version` for this connection. Unchanged across commits on *this*
    /// connection, but bumps whenever ANY OTHER connection — including another process — commits.
    /// A host that polls it learns when an external writer mutated the workspace, with no daemon.
    pub fn data_version(&self) -> rusqlite::Result<i64> {
        self.conn
            .pragma_query_value(None, "data_version", |r| r.get(0))
    }

    /// Export the full op log (the sync payload), in the CRDT order `(lamport, site)` — and, between
    /// the ops of a historical same-site collision, in the order this log holds them (`rowid`,
    /// 6j6v.htz7). That last key is the fold's tie-break: [`refold`](Self::refold) folds in this
    /// order, and an equal version beats nothing, so the op held first keeps a register both write
    /// — the same op ingest kept, and the same one every replica of the stream kept, because the
    /// origin pushes in its `rowid` order.
    pub fn export(&self) -> Vec<Op> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT op_id, lamport, site, domain, target_kind, target_id, field, op_type,
                        value, author, wall_clock, key_id, sig FROM ops
                 ORDER BY lamport, site, rowid",
            )
            .unwrap();
        stmt.query_map([], |r| {
            Ok(Op {
                op_id: r.get(0)?,
                lamport: r.get(1)?,
                site: r.get(2)?,
                domain: r.get(3)?,
                target_kind: r.get(4)?,
                target_id: r.get(5)?,
                field: r.get(6)?,
                op_type: r.get(7)?,
                value: r.get(8)?,
                author: r.get(9)?,
                wall_clock: r.get(10)?,
                key_id: r.get(11)?,
                sig: r.get(12)?,
            })
        })
        .unwrap()
        .map(Result::unwrap)
        .collect()
    }

    /// The ops with these ids, in log order — what a caller that already knows WHICH ops it wants
    /// (a border thread's, nxf 6j6v.4gp2) copies to another log, instead of exporting all of them.
    pub fn ops_with_ids(&self, ids: &[String]) -> Vec<Op> {
        let mut out = Vec::with_capacity(ids.len());
        let mut stmt = self
            .conn
            .prepare(
                "SELECT op_id, lamport, site, domain, target_kind, target_id, field, op_type,
                        value, author, wall_clock, key_id, sig FROM ops WHERE op_id = ?1",
            )
            .unwrap();
        for id in ids {
            let op = stmt
                .query_row([id], |r| {
                    Ok(Op {
                        op_id: r.get(0)?,
                        lamport: r.get(1)?,
                        site: r.get(2)?,
                        domain: r.get(3)?,
                        target_kind: r.get(4)?,
                        target_id: r.get(5)?,
                        field: r.get(6)?,
                        op_type: r.get(7)?,
                        value: r.get(8)?,
                        author: r.get(9)?,
                        wall_clock: r.get(10)?,
                        key_id: r.get(11)?,
                        sig: r.get(12)?,
                    })
                })
                .optional()
                .unwrap();
            out.extend(op);
        }
        out.sort_by_key(|o| (o.lamport, o.site));
        out
    }

    /// Whether this log holds the op `op_id`.
    pub fn holds_op(&self, op_id: &str) -> bool {
        self.conn
            .query_row("SELECT 1 FROM ops WHERE op_id = ?1", [op_id], |_| Ok(()))
            .optional()
            .unwrap()
            .is_some()
    }

    /// Merge foreign ops: advance the Lamport clock past each, fold it in via its domain's reducer.
    /// Ops with an unknown / malformed shape (or unknown domain) are **stored but not folded**
    /// (forward-compat, §7) and returned so the caller can see what was deferred; a deferred op
    /// never aborts the batch and is never dropped (a later version can resurface it via
    /// [`refold`]).
    ///
    /// **The returned vec also carries an op the log REFUSED** (6j6v.fc5p): one whose
    /// `(lamport, site)` coordinate is already held by one of this replica's OWN ops. That is a
    /// broken precondition rather than a forward-compat case — another replica minting this
    /// replica's coordinates means the two share a `site_id`, which 63 bits of ULID entropy make
    /// unreachable between real replicas (`workspace::fresh_replica`), or that the op is forged. It
    /// rides the same channel because the honest statement about both is identical — *this store
    /// did not take this op into its views* — and because the alternative, letting `INSERT OR
    /// IGNORE` skip it as though it were a re-delivery, is precisely the silence fc5p removed.
    ///
    /// **A coordinate only received ops hold is NOT refused** (6j6v.htz7). Two ops of one foreign
    /// site on one coordinate are that site's own history: logs written before fc5p carry such
    /// pairs, their origin keeps both, and a replica that refused the second would show a
    /// different board for good — the log is append-only and the relay never delivers the op again.
    /// So the op is taken in and folded, and the coordinate index loses its uniqueness as it has on
    /// the origin ([`schema::ensure_op_coordinate_index`]). Between the two, the fold keeps the one
    /// this log holds first — the order the origin pushed them in; see [`export`](Self::export).
    ///
    /// **Clock semantics**: after each foreign op the clock is advanced to `max(clock, op.lamport)`;
    /// the next local write then calls `tick()` (`+1`). This is the standard Lamport rule — the pair
    /// `(lamport, site)` is a total order consistent with causality, NOT wall-clock chronology.
    /// Two bounds make it safe against a writer who picks the number (6j6v.m19v): an op past
    /// [`MAX_LAMPORT`](crate::model::MAX_LAMPORT) is kept and returned as not folded, but neither
    /// folds nor moves the clock; and no received op moves the clock past
    /// [`CLOCK_CEILING`](crate::model::CLOCK_CEILING). The constants' docs say why both.
    ///
    /// **Trust semantics** (6j6v.pzkb): every merged op is VERIFIED — its signature checked against
    /// the key its `key_id` names — and the verdict recorded beside it
    /// ([`Provenance`]: `verified`, `invalid` or `unsigned`). The verdict decides nothing here: an
    /// op is stored and folded exactly the same whatever it is, because the board's convergence
    /// must not depend on trust. It decides only whether an ACTION may follow the op
    /// ([`acts_on`](Self::acts_on)). Its [`author`](Op::author) is still whatever its origin wrote
    /// and is neither checked nor rewritten — the name is for display, authority is the key's.
    pub fn apply(&mut self, ops: &[Op]) -> Vec<Op> {
        let mut deferred = Vec::new();
        for op in ops {
            if op.lamport_in_bound() {
                let observed = op.lamport.min(crate::model::CLOCK_CEILING);
                if observed > self.clock {
                    self.clock = observed;
                }
            }
            match self.ingest(op, Provenance::of_received(op)) {
                Ingest::Deferred | Ingest::Collided => deferred.push(op.clone()),
                Ingest::Folded | Ingest::AlreadySeen => {}
            }
        }
        deferred
    }

    /// Re-seal ops an in-place rewrite changed (6j6v.pzkb) — the prefix remap (T-remap §8) rewrites
    /// ids and free text inside the log, which leaves each op's signature describing bytes the log
    /// no longer holds. This replica's OWN ops are signed again with its key; every other one is
    /// verified again, which for a signed op means `invalid` from here on — honest, since it is no
    /// longer what its author signed. `ops` are the ops as they now stand.
    ///
    /// Runs inside the caller's transaction (it opens none), so the rewrite and its re-seal commit
    /// together.
    pub fn reseal(&self, ops: &[Op]) {
        for op in ops {
            let provenance: Option<String> = self
                .conn
                .query_row(
                    "SELECT provenance FROM ops WHERE op_id = ?1",
                    [&op.op_id],
                    |r| r.get(0),
                )
                .optional()
                .unwrap();
            match provenance.as_deref().and_then(Provenance::parse) {
                None => {}
                Some(Provenance::Own) => {
                    let mut sealed = op.clone();
                    self.key.seal(&mut sealed);
                    self.conn
                        .execute(
                            "UPDATE ops SET key_id = ?2, sig = ?3 WHERE op_id = ?1",
                            params![sealed.op_id, sealed.key_id, sealed.sig],
                        )
                        .unwrap();
                }
                Some(_) => {
                    self.conn
                        .execute(
                            "UPDATE ops SET provenance = ?2 WHERE op_id = ?1",
                            params![op.op_id, Provenance::of_received(op).as_str()],
                        )
                        .unwrap();
                }
            }
        }
    }

    /// Resurface (§7): re-fold every foldable op in the durable log into the materialized views.
    /// Idempotent — the fold is keep-if-beats / observed-remove / grow-only, so re-applying an
    /// already-folded op is a no-op. After an upgrade that understands an op shape previously
    /// stored-but-skipped, this materializes those ops. The views are a pure fold of the log.
    pub fn refold(&mut self) {
        self.conn.execute_batch("BEGIN").unwrap();
        self.fold_whole_log();
        self.conn.execute_batch("COMMIT").unwrap();
    }

    /// Fold every foldable op of the log, inside the caller's transaction.
    fn fold_whole_log(&self) {
        for op in &self.export() {
            if let Some(r) = self.folder_for(op) {
                fold(&self.conn, r, op);
            }
        }
    }

    /// The fold revision of this store's reducers (6j6v.y3r4) — their [`Reducer::fold_revision`]s
    /// added up. A product store registers one reducer, so this is that reducer's revision; the sum
    /// only keeps a store with several from mistaking one reducer's bump for none.
    pub fn fold_revision(&self) -> i64 {
        self.reducers.iter().map(|r| r.fold_revision()).sum()
    }

    /// The fold revision of the reducer registered for `domain`, or `None` when none is — the ONE
    /// revision a based image may claim for a product (6j6v.0cfa). Read off the store rather than
    /// passed in, so a snapshot cannot name a revision its views were not folded at.
    pub fn fold_revision_of(&self, domain: &str) -> Option<i64> {
        self.reducers
            .iter()
            .find(|r| r.domain() == domain)
            .map(|r| r.fold_revision())
    }

    /// What `view_watermarks` records for `store_id` beside `folded_through`: the fold revision the
    /// views were folded at, and how far a binary AT that revision has folded (`(0, 0)` when there
    /// is no row). An older binary writing the same file advances `folded_through` only — it does
    /// not know the other two — so `revision_through` falling behind is how its writes are found.
    fn recorded_revision(&self, store_id: &str) -> (i64, i64) {
        self.conn
            .query_row(
                "SELECT fold_revision, revision_through FROM view_watermarks WHERE store_id = ?1",
                params![store_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional()
            .unwrap()
            .unwrap_or((0, 0))
    }

    /// Bind this store to `store_id` and rebuild its views — clear them and fold the whole log
    /// again — when this binary's fold revision (6j6v.y3r4) cannot vouch for them:
    ///
    /// - they were folded at an OLDER revision than its reducers', or
    /// - they are at its revision, but ops were taken in since that this revision did not fold
    ///   (`revision_through` behind the log): an older binary folding into the same file advances
    ///   `folded_through` and nothing else, and what it wrote is its own rule's answer.
    ///
    /// A REBUILD, not a refold: a refold folds over the views as they stand, and a row a different
    /// rule resolved (or a column an older fold never filled) is not corrected by folding the same
    /// ops over it again. Decided again under the write lock, so two processes opening one file do
    /// not both rebuild. A store at an older revision than the file's leaves it alone — the newer
    /// binary catches up after it. Returns whether it rebuilt.
    ///
    /// **A BASED store refuses instead** (6j6v.0cfa): the rebuild's first act is to EMPTY the views
    /// it is about to re-derive from the whole log, and a based store holds no log below its base —
    /// so the rebuild would not produce worse views, it would produce none. The refusal is named
    /// ([`NeedsHistory`](crate::image::NeedsHistory)) and writes nothing, and the answer to it is a
    /// snapshot taken at this build's revisions, which only the caller can fetch.
    fn bind_views(&mut self, store_id: &str) -> Result<bool, crate::image::NeedsHistory> {
        self.views_key = Some(store_id.to_string());
        let ours = self.fold_revision();
        let needs_rebuild = |s: &Self| {
            let (recorded, revision_through) = s.recorded_revision(store_id);
            recorded < ours || (recorded == ours && revision_through < s.max_op_rowid())
        };
        if !needs_rebuild(self) {
            return Ok(false);
        }
        if let Some(base) = self.log_base() {
            let (recorded, _) = self.recorded_revision(store_id);
            return Err(crate::image::NeedsHistory::Rebuild {
                of: store_id.to_string(),
                recorded,
                ours,
                base: base.relay_position,
            });
        }
        self.begin_immediate_patiently();
        let rebuilt = needs_rebuild(self);
        if rebuilt {
            for reducer in &self.reducers {
                reducer.clear_views(&self.conn);
            }
            self.fold_whole_log();
            let boundary = self.max_op_rowid();
            self.conn
                .execute(
                    "INSERT INTO view_watermarks(store_id, folded_through, fold_revision, revision_through)
                     VALUES(?1, ?2, ?3, ?2)
                     ON CONFLICT(store_id) DO UPDATE SET folded_through = excluded.folded_through,
                         fold_revision = excluded.fold_revision,
                         revision_through = excluded.revision_through",
                    params![store_id, boundary, ours],
                )
                .unwrap();
        }
        self.conn.execute_batch("COMMIT").unwrap();
        Ok(rebuilt)
    }

    /// `BEGIN IMMEDIATE` for a rebuild, waiting as long as another process holds the write lock —
    /// which may be another opener rebuilding the same file (review of PR #22, Integrity #3). A
    /// rebuild folds the whole log under that lock, which can outlast the connection's busy
    /// timeout; the waiter takes the lock afterwards, finds the views current and does nothing.
    /// Gives up, loudly, only after ten minutes — a lock held that long is no rebuild.
    fn begin_immediate_patiently(&self) {
        let started = std::time::Instant::now();
        loop {
            match self.conn.execute_batch("BEGIN IMMEDIATE") {
                Ok(()) => return,
                Err(rusqlite::Error::SqliteFailure(e, _))
                    if e.code == rusqlite::ErrorCode::DatabaseBusy
                        && started.elapsed() < std::time::Duration::from_secs(600) =>
                {
                    std::thread::sleep(std::time::Duration::from_millis(100));
                }
                Err(e) => panic!("cannot take the write lock to rebuild the views: {e}"),
            }
        }
    }

    /// The highest `ops.rowid` the `store_id` product store has folded into its views (0 if it has
    /// never folded). The snapshot boundary against which [`refold_if_behind`] decides whether the
    /// log advanced out-of-band (aye.36).
    pub fn folded_through(&self, store_id: &str) -> i64 {
        self.conn
            .query_row(
                "SELECT folded_through FROM view_watermarks WHERE store_id = ?1",
                params![store_id],
                |r| r.get(0),
            )
            .unwrap_or(0)
    }

    /// The current snapshot boundary of the durable log: its max `ops.rowid` (0 when empty).
    fn max_op_rowid(&self) -> i64 {
        self.conn
            .query_row("SELECT COALESCE(MAX(rowid), 0) FROM ops", [], |r| r.get(0))
            .unwrap()
    }

    /// Raise the bound store's folded-through watermark to `rowid` (monotonic: never lowers it).
    /// A no-op for a raw substrate store, which binds no `views_key`.
    ///
    /// `revision_through` moves with it only while the recorded fold revision is this binary's own
    /// (6j6v.y3r4): a binary of another revision folding here is exactly what that mark exists to
    /// notice, so it must not be the one to move it. This form is for after a fold of the WHOLE log
    /// at this revision, which vouches for every op up to `rowid`; one op's ingest uses
    /// [`advance_watermark_after`](Self::advance_watermark_after).
    fn advance_watermark(&self, rowid: i64) {
        if let Some(key) = &self.views_key {
            self.conn
                .execute(
                    "INSERT INTO view_watermarks(store_id, folded_through, fold_revision, revision_through)
                     VALUES(?1, ?2, ?3, ?2)
                     ON CONFLICT(store_id) DO UPDATE SET
                         folded_through = MAX(folded_through, excluded.folded_through),
                         revision_through = CASE WHEN fold_revision = excluded.fold_revision
                             THEN MAX(revision_through, excluded.revision_through)
                             ELSE revision_through END",
                    params![key, rowid, self.fold_revision()],
                )
                .unwrap();
        }
    }

    /// [`advance_watermark`](Self::advance_watermark) for ONE op just ingested at `rowid` — which
    /// vouches for that op alone. `revision_through` moves to it only when it already stands at the
    /// op before (review of PR #22, Integrity #2): a long-lived handle whose next write lands after
    /// rows an older binary appended in between would otherwise jump the mark over them, and they
    /// would never be rebuilt. Left behind, the mark makes the next open rebuild.
    fn advance_watermark_after(&self, rowid: i64) {
        if let Some(key) = &self.views_key {
            self.conn
                .execute(
                    "INSERT INTO view_watermarks(store_id, folded_through, fold_revision, revision_through)
                     VALUES(?1, ?2, ?3, CASE WHEN ?2 = (SELECT MIN(rowid) FROM ops) THEN ?2 ELSE 0 END)
                     ON CONFLICT(store_id) DO UPDATE SET
                         folded_through = MAX(folded_through, excluded.folded_through),
                         revision_through = CASE
                             WHEN fold_revision = excluded.fold_revision
                              AND revision_through >= COALESCE(
                                      (SELECT MAX(rowid) FROM ops WHERE rowid < ?2), 0)
                             THEN MAX(revision_through, ?2)
                             ELSE revision_through END",
                    params![key, rowid, self.fold_revision()],
                )
                .unwrap();
        }
    }

    /// Open hook (aye.36): bind this store to its `store_id` watermark, then — if the shared log
    /// advanced beyond it (foreign ops landed out-of-band, e.g. an nxs sync pull that moved the
    /// op-log without folding this product's views) — [`refold`] once and advance the watermark to
    /// the log's boundary. When already current it does nothing, so reads stay O(1) (no needless
    /// refold). Idempotent: the fold is keep-if-beats, so a refold can never change the converged
    /// value (guarded by the differential oracle). The product store calls this right after
    /// registering its reducer.
    ///
    /// First (6j6v.y3r4) the views are rebuilt when this binary's fold revision cannot vouch for
    /// them — see [`bind_views`](Self::bind_views); a rebuild folds the whole log, so nothing is
    /// left to catch up after it.
    pub fn refold_if_behind(&mut self, store_id: &str) -> Result<(), crate::image::NeedsHistory> {
        if self.bind_views(store_id)? {
            return Ok(());
        }
        let boundary = self.max_op_rowid();
        if boundary > self.folded_through(store_id) {
            self.refold();
            self.advance_watermark(boundary);
        }
        Ok(())
    }

    /// This store's IMAGE (6j6v.mxt2): the whole log, the views of every registered reducer, and
    /// how far this store had folded — read in ONE transaction, so the three describe one state of
    /// the file even while another process writes to it. See [`crate::image`].
    pub fn image(&self) -> rusqlite::Result<crate::image::Image> {
        use crate::image;
        // A read transaction: the first SELECT fixes the snapshot every later one reads from.
        // Dropped rather than committed — it wrote nothing.
        let tx = self.conn.unchecked_transaction()?;
        let ops = image::dump(&tx, "ops", true)?;
        let mut views = Vec::new();
        for reducer in &self.reducers {
            for table in reducer.view_tables() {
                views.push(image::dump(&tx, table, false)?);
            }
        }
        let folded_through = match &self.views_key {
            Some(key) => self.folded_through(key),
            None => 0,
        };
        let schema_version = schema::schema_version(&tx)?;
        let min_compatible = schema::db_min_compatible(&tx)?;
        drop(tx);
        Ok(image::Image {
            engine: image::ENGINE_VERSION.to_string(),
            schema_version,
            min_compatible,
            ops,
            views_of: self.views_key.clone().filter(|_| !views.is_empty()),
            folded_through,
            fold_revision: self.fold_revision(),
            views,
            base: None,
        })
    }

    /// This store's BASED image (6j6v.0cfa): the same views, and instead of the log below
    /// `relay_position` only what the views cannot stand in for — the residue, the ops of
    /// `kept_domains`, and the [`Base`](crate::image::Base) that carries the rest.
    ///
    /// **An op is dropped only when a registered reducer folded it.** The views hold what a fold
    /// produced; an op no reducer here could fold produced nothing and would be lost, so it rides
    /// along as residue. That rule is what makes a half-registered exporter safe rather than
    /// lossy: a store with only the task reducer keeps every `message` and `fact` op in full,
    /// because nothing here folded them — the image is merely bigger, never short. It is also why
    /// an exporter that MEANS to drop a product's log must register that product's reducer, and why
    /// the import refuses an image whose `view_bases` name a reducer the loader lacks.
    ///
    /// `relay_position` is the sync layer's: the position the whole log reaches, which the caller
    /// has already established against the relay. This store only records it.
    pub fn based_image(
        &self,
        relay_position: i64,
        kept_domains: &[&str],
        view_bases: Vec<crate::image::ViewBase>,
    ) -> Result<crate::image::Image, crate::image::ImageError> {
        let mut image = self.image()?;
        let clock = high_water_mark(&self.conn)?;
        let log = crate::image::typed_log(&image.ops)?;
        let mut residue = 0usize;
        let mut keep = Vec::with_capacity(log.len());
        for (row, cells) in log.iter().zip(image.ops.rows.iter()) {
            let folded = self.folder_for(&row.op()).is_some();
            if !folded {
                residue += 1;
            }
            if !folded || kept_domains.contains(&row.domain.as_str()) {
                keep.push(cells.clone());
            }
        }
        image.ops.rows = keep;
        image.base = Some(crate::image::Base {
            relay_position,
            clock,
            residue,
            kept_domains: kept_domains.iter().map(|d| d.to_string()).collect(),
            view_bases,
            // The snapshot writer's to fill: the anchor is the relay's, and the dropped digest is
            // defined by the snapshot format, not by the substrate.
            anchor: None,
            dropped: 0,
            dropped_digest: String::new(),
        });
        // A based image may only be loaded by a build that reads `log_base`: its clock lives there
        // and nowhere else (see `schema::BASED_MIN_COMPATIBLE`).
        image.min_compatible = image.min_compatible.max(schema::BASED_MIN_COMPATIBLE);
        Ok(image)
    }

    /// The base this store stands on, when it started from a based image (6j6v.0cfa).
    ///
    /// Panics when the row cannot be read, as [`op_count`](Self::op_count) does: an error read as
    /// "not based" would let a view rebuild empty what only the missing log could re-derive.
    pub fn log_base(&self) -> Option<crate::image::LogBase> {
        log_base(&self.conn).expect("reading log_base")
    }

    /// Whether this store holds no ops below a relay position — see [`log_base`](Self::log_base).
    pub fn is_based(&self) -> bool {
        self.log_base().is_some()
    }

    /// Start this store from `image` (6j6v.mxt2): take its log, and take its views as they are when
    /// this engine would have folded exactly those — otherwise fold them again from the log it
    /// brought. The store must be EMPTY; nothing is written when this returns an error.
    ///
    /// **Views are taken only on a full match**: the same engine version (see
    /// [`ENGINE_VERSION`](crate::image::ENGINE_VERSION) for why a schema match is not enough), the
    /// same schema, the same product, the same tables. Anything else is [`Loaded::Refolded`] with the
    /// reason — never a view read as something it is not.
    ///
    /// **The log keeps its rowids and its shape.** The rowids come across unchanged, so the
    /// folded-through watermark names the same op here as where the image was taken. And the
    /// `(lamport, site)` index is rebuilt for the log that arrived: a log written before 6j6v.fc5p
    /// may hold two ops on one coordinate, which a fresh store's UNIQUE index would refuse — so the
    /// index takes the shape `ensure_op_coordinate_index` gives that log on any open, and this
    /// replica holds exactly what its source held.
    ///
    /// [`Loaded::Refolded`]: crate::image::Loaded::Refolded
    pub fn load_image(
        &mut self,
        image: &crate::image::Image,
    ) -> Result<crate::image::Loaded, crate::image::ImageError> {
        use crate::image::{self, ImageError, Loaded, RefoldReason};
        if image.min_compatible > schema::SCHEMA_VERSION {
            return Err(ImageError::TooNew {
                min_compatible: image.min_compatible,
                ours: schema::SCHEMA_VERSION,
            });
        }
        // Everything the log will be read back as is checked BEFORE anything is written — see
        // `image::typed_log` for why a load must be total over its input.
        let log = image::typed_log(&image.ops)?;
        // Verified before the write lock is taken: the checks are the slow part, and nothing they
        // read can change under a sibling process.
        let verdicts = image::verdicts(&log);
        let held = self.op_count();
        if held > 0 {
            return Err(ImageError::NotEmpty { ops: held });
        }
        let ours: HashSet<&str> = self
            .reducers
            .iter()
            .flat_map(|r| r.view_tables().iter().copied())
            .collect();
        let theirs: HashSet<&str> = image.views.iter().map(|t| t.name.as_str()).collect();
        if let Some(base) = &image.base {
            return self.load_based_image(image, base, &log, &verdicts, &ours, &theirs);
        }
        let verdict = if image.views.is_empty() || image.views_of.is_none() {
            Err(RefoldReason::NoViews)
        } else if image.engine != image::ENGINE_VERSION {
            Err(RefoldReason::OtherEngine {
                written_by: image.engine.clone(),
            })
        } else if image.schema_version != schema::SCHEMA_VERSION {
            Err(RefoldReason::OtherSchema {
                written_at: image.schema_version,
            })
        } else if image.fold_revision != self.fold_revision() {
            Err(RefoldReason::OtherRevision {
                written_at: image.fold_revision,
            })
        } else if image.views_of != self.views_key
            || theirs != ours
            || !self.views_cover_every_column(image)?
        {
            Err(RefoldReason::OtherViews)
        } else {
            Ok(())
        };

        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        match self.write_image(image, &log, &verdicts, verdict.is_ok()) {
            Ok(()) => self.conn.execute_batch("COMMIT")?,
            Err(e) => {
                // The root cause is what the caller must see; a failed ROLLBACK would mask it, and
                // SQLite rolls back an open transaction on close regardless.
                let _ = self.conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
        // The clock from the rows just checked, not from a read of the file: nothing that runs
        // after the commit may be able to fail on what the image put there. An image brings only
        // RECEIVED ops (the store was empty), so within the bound and under the ceiling, as for
        // any received op (6j6v.m19v).
        if let Some(highest) = log
            .iter()
            .map(|r| r.lamport)
            .filter(|&l| l <= crate::model::MAX_LAMPORT)
            .max()
        {
            self.clock = self.clock.max(highest.min(crate::model::CLOCK_CEILING));
        }

        match verdict {
            Ok(()) => {
                // Views that were behind their own log where the image was taken (another product
                // appended after this one last folded) catch up now, exactly as they would on the
                // next open — rather than leaving this handle behind until then.
                if let Some(key) = self.views_key.clone() {
                    let boundary = self.max_op_rowid();
                    if boundary > self.folded_through(&key) {
                        self.refold();
                        self.advance_watermark(boundary);
                    }
                }
                Ok(Loaded::Views)
            }
            Err(reason) => {
                self.refold();
                self.advance_watermark(self.max_op_rowid());
                Ok(Loaded::Refolded(reason))
            }
        }
    }

    /// The BASED half of [`load_image`](Self::load_image) (6j6v.0cfa, spec §4.5): an image that
    /// carries its state without the ops below its relay position.
    ///
    /// **The views are TAKEN or the image is REFUSED — there is no third answer.** That is the one
    /// structural difference from an ordinary image, and it is not a policy choice: an ordinary
    /// image that this build would fold differently is folded again from the log it brought, and a
    /// based image has no such log. So every mismatch becomes a named refusal that writes nothing
    /// ([`NeedsRevision`], [`NeedsSchema`]), and the caller's answer is a snapshot taken at this
    /// build's own revisions — never a local repair.
    ///
    /// **The engine version is not the key here; the fold revision is.** An ordinary image compares
    /// `ENGINE_VERSION`, because a reducer can change what it produces without the schema moving
    /// and the version is the only honest proxy. A based image carries each product's fold revision
    /// (6j6v.y3r4), which says that same thing exactly rather than by proxy — so two builds of the
    /// same revisions may exchange based snapshots, which is what makes them useful across a
    /// release at all.
    ///
    /// Four things are written beyond the views and the carried log:
    ///
    /// 1. the `log_base` row — the position, the clock floor, the residue count;
    /// 2. this file's own compatibility floor, raised to [`schema::BASED_MIN_COMPATIBLE`], so a
    ///    binary that does not read that row refuses the file instead of minting against a clock of
    ///    zero;
    /// 3. one `view_watermarks` row per carried product, at THIS build's revision and at the
    ///    carried log's own boundary — not at the source's, which stands above every rowid this
    ///    store holds and would hide a later unfolded op from `refold_if_behind` for good;
    /// 4. the residue's fold, afterwards: an op the source could not fold and this build can folds
    ///    now, which is additive over taken views because every effect is a join (spec §4.5 step 6).
    ///
    /// [`NeedsRevision`]: crate::image::ImageError::NeedsRevision
    /// [`NeedsSchema`]: crate::image::ImageError::NeedsSchema
    fn load_based_image(
        &mut self,
        image: &crate::image::Image,
        base: &crate::image::Base,
        log: &[crate::image::LogRow],
        verdicts: &[Provenance],
        ours: &HashSet<&str>,
        theirs: &HashSet<&str>,
    ) -> Result<crate::image::Loaded, crate::image::ImageError> {
        use crate::image::{ImageError, Loaded};
        if base.relay_position < 0 || base.clock < 0 {
            return Err(ImageError::Malformed(format!(
                "a base at position {} with clock {}",
                base.relay_position, base.clock
            )));
        }
        if image.schema_version != schema::SCHEMA_VERSION {
            return Err(ImageError::NeedsSchema {
                written_at: image.schema_version,
                ours: schema::SCHEMA_VERSION,
            });
        }
        // Every product whose views ride along must have a reducer HERE, folding at the same
        // revision — else this store would serve rows it can never fold another op into.
        for vb in &base.view_bases {
            let mine = self
                .reducers
                .iter()
                .find(|r| r.domain() == vb.domain)
                .map(|r| r.fold_revision());
            if mine != Some(vb.fold_revision) {
                return Err(ImageError::NeedsRevision {
                    of: vb.of.clone(),
                    domain: vb.domain.clone(),
                    snapshot: vb.fold_revision,
                    ours: mine,
                });
            }
        }
        // And every product THIS store folds must be carried: taking an image that has no views
        // for one would leave it with no state and no log to fold one from.
        for reducer in &self.reducers {
            if reducer.view_tables().is_empty() {
                continue;
            }
            if !base.view_bases.iter().any(|v| v.domain == reducer.domain()) {
                return Err(ImageError::MissingViewBase {
                    domain: reducer.domain().to_string(),
                });
            }
        }
        // And the tables carried must be EXACTLY the ones this store folds into, with every column
        // it reads. Not a superset: the views are written as they are, so a table no reducer here
        // folds into — `ops`, `log_base`, `view_watermarks` — would be written past the typed log,
        // the verdicts and the account. An ordinary image is held to the same equality above.
        if ours != theirs || !self.views_cover_every_column(image)? {
            let sorted = |set: &HashSet<&str>| {
                let mut v: Vec<String> = set.iter().map(|t| t.to_string()).collect();
                v.sort();
                v
            };
            return Err(ImageError::ViewsDiffer {
                carried: sorted(theirs),
                folded: sorted(ours),
            });
        }
        let boundary = image.max_rowid();
        self.conn.execute_batch("BEGIN IMMEDIATE")?;
        let write = |s: &Self| -> Result<(), ImageError> {
            s.write_image(image, log, verdicts, false)?;
            for table in &image.views {
                crate::image::insert_view(&s.conn, &table.name, table)?;
            }
            for vb in &base.view_bases {
                s.conn.execute(
                    "INSERT INTO view_watermarks(store_id, folded_through, fold_revision, revision_through)
                     VALUES(?1, ?2, ?3, ?2)
                     ON CONFLICT(store_id) DO UPDATE SET folded_through = excluded.folded_through,
                         fold_revision = excluded.fold_revision,
                         revision_through = excluded.revision_through",
                    params![vb.of, boundary, vb.fold_revision],
                )?;
            }
            // Capped as any RECEIVED coordinate is (6j6v.m19v): an image is received, and a clock
            // floor from outside must not be able to park this replica at the top of the range.
            s.conn.execute(
                "INSERT INTO log_base(id, relay_position, clock, residue_count, anchor, dropped,
                     dropped_digest)
                 VALUES(1, ?1, ?2, ?3, ?4, ?5, ?6)",
                params![
                    base.relay_position,
                    base.clock.min(crate::model::CLOCK_CEILING),
                    base.residue as i64,
                    base.anchor,
                    base.dropped as i64,
                    base.dropped_digest
                ],
            )?;
            Ok(())
        };
        match write(self) {
            Ok(()) => self.conn.execute_batch("COMMIT")?,
            Err(e) => {
                let _ = self.conn.execute_batch("ROLLBACK");
                return Err(e);
            }
        }
        // After the commit, so a refused import leaves the header as it found it. Raise-only, the
        // same no-downgrade discipline `migrate` keeps.
        let floor = schema::db_min_compatible(&self.conn)?.max(schema::BASED_MIN_COMPATIBLE);
        self.conn
            .pragma_update(None, "application_id", floor)
            .map_err(ImageError::Storage)?;
        self.clock = self
            .clock
            .max(base.clock.min(crate::model::CLOCK_CEILING))
            .max(
                log.iter()
                    .map(|r| r.lamport)
                    .filter(|&l| l <= crate::model::MAX_LAMPORT)
                    .max()
                    .unwrap_or(0)
                    .min(crate::model::CLOCK_CEILING),
            );
        // The residue, for a shape this build understands and the source did not (spec step 6).
        // Additive over taken views: every effect is a join, so an op already folded folds to
        // itself. NOT `refold_if_behind` — that one would REBUILD, which is the very thing a based
        // store cannot do.
        self.refold();
        Ok(Loaded::Views)
    }

    /// The writing half of [`load_image`](Self::load_image), inside the transaction it holds: the
    /// log, the coordinate index in the shape that log calls for, and — when `with_views` — the
    /// views and the folded-through watermark.
    fn write_image(
        &self,
        image: &crate::image::Image,
        log: &[crate::image::LogRow],
        verdicts: &[Provenance],
        with_views: bool,
    ) -> Result<(), crate::image::ImageError> {
        use crate::image;
        // Asked again under the write lock: the check in `load_image` fails fast, this one is the
        // one a sibling process writing in between cannot slip past.
        let held = self.op_count();
        if held > 0 {
            return Err(image::ImageError::NotEmpty { ops: held });
        }
        // Without the index while the log goes in (faster, and a pre-fc5p duplicate coordinate must
        // not be refused), then rebuilt in the shape this log calls for. A rollback puts the
        // dropped index back with everything else.
        self.conn
            .execute_batch("DROP INDEX IF EXISTS ops_lamport_site;")?;
        image::insert_log(&self.conn, log, verdicts)?;
        schema::ensure_op_coordinate_index(&self.conn)?;
        if with_views {
            for table in &image.views {
                image::insert_view(&self.conn, &table.name, table)?;
            }
            if let Some(key) = &self.views_key {
                // Taken only at this store's own fold revision (see `load_image`), so they are
                // recorded at it — and as folded by it, through where their source had folded.
                self.conn.execute(
                    "INSERT INTO view_watermarks(store_id, folded_through, fold_revision, revision_through)
                     VALUES(?1, ?2, ?3, ?2)
                     ON CONFLICT(store_id) DO UPDATE SET folded_through = excluded.folded_through,
                         fold_revision = excluded.fold_revision,
                         revision_through = excluded.revision_through",
                    params![key, image.folded_through, self.fold_revision()],
                )?;
            }
        }
        Ok(())
    }

    /// Whether every column this store's view tables have is one the image carries.
    ///
    /// **Not equality, on purpose.** A database created long ago keeps columns its engine no longer
    /// writes — the additive migration rule never drops one; the real manufakt.io board still has
    /// `items.belongs_to` from before parenthood moved onto edges — and the engine that took the
    /// image never reads such a column, so leaving it behind loses nothing. A column THIS store has
    /// and the image lacks is the other case: one this engine reads and the image cannot fill.
    fn views_cover_every_column(&self, image: &crate::image::Image) -> rusqlite::Result<bool> {
        for table in &image.views {
            let carried: HashSet<&str> = table.columns.iter().map(String::as_str).collect();
            let needed = crate::image::columns_of(&self.conn, &table.name)?;
            if needed
                .keys()
                .any(|c| c != "rowid" && !carried.contains(c.as_str()))
            {
                return Ok(false);
            }
        }
        Ok(true)
    }

    /// Force a one-time refold + watermark rebind after THIS product's **view schema changed** — it
    /// now folds an op shape a prior binary stored-but-skipped. Unlike [`refold_if_behind`] it
    /// refolds **unconditionally**: the behind-check is not enough here, because the prior binary
    /// refolded everything else and advanced the folded-through watermark **past** the skipped op's
    /// rowid, so `max_op_rowid == folded_through` and `refold_if_behind` would be a no-op while the
    /// op stays unfolded forever. The caller gates this on an actual schema change (a migration that
    /// added a column), so steady-state reopens still take the O(1) [`refold_if_behind`] path.
    /// Idempotent: the fold is keep-if-beats, so forcing a refold never changes a converged value.
    pub fn force_refold(&mut self, store_id: &str) -> Result<(), crate::image::NeedsHistory> {
        if self.bind_views(store_id)? {
            return Ok(());
        }
        self.refold();
        self.advance_watermark(self.max_op_rowid());
        Ok(())
    }
}

/// Where a local op's `target_id` comes from: the caller, or the op's own id behind a prefix
/// ([`Store::emit_owned`]).
enum Target<'a> {
    Given(&'a str),
    Owned(&'a str),
}

/// Fold `op` through `reducer`: its [described changes](crate::change), carried out by the SQLite
/// applier inside the caller's transaction. A failure here is a broken view schema, never a bad op
/// (an op the reducer cannot fold never reaches it), so it panics like every other fold statement.
fn fold(conn: &Connection, reducer: &dyn Reducer, op: &Op) {
    crate::change::apply_sqlite(conn, &reducer.changes(op)).unwrap();
}

/// The panic of an infallible write whose lock was not taken — said in words, because the
/// `unwrap` it replaces said only `Err(SqliteFailure(...))`.
fn lock_not_taken(e: &rusqlite::Error) -> String {
    format!(
        "a local write could not take the database's write lock: {e} — callers that must not \
         panic on this write through `try_emit`"
    )
}

/// The first Lamport number at or above `taken` that no op on `site` holds, given that `taken` is
/// held — the end of the squatted run that starts there, plus one (6j6v.m19v, review of PR #489).
/// One query however long the run: among the run's ops, the lowest one whose successor number is
/// free on this site.
fn first_free_coordinate(conn: &Connection, site: i64, taken: i64) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT MIN(o.lamport) + 1 FROM ops o
          WHERE o.site = ?1 AND o.lamport >= ?2
            AND NOT EXISTS(SELECT 1 FROM ops n WHERE n.site = ?1 AND n.lamport = o.lamport + 1)",
        [site, taken],
        |r| r.get(0),
    )
}

/// Append `op` to the log with this replica's verdict on it; the number of rows inserted — 0 when
/// either uniqueness constraint skipped it.
fn insert_op(conn: &Connection, op: &Op, provenance: Provenance) -> usize {
    conn.execute(
        "INSERT OR IGNORE INTO ops
         (op_id, lamport, site, domain, target_kind, target_id, field, op_type, value, author,
          wall_clock, key_id, sig, provenance)
         VALUES (?1,?2,?3,?4,?5,?6,?7,?8,?9,?10,?11,?12,?13,?14)",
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
            provenance.as_str()
        ],
    )
    .unwrap()
}

/// Whether the log refuses `op`'s coordinate (6j6v.htz7): for a local op (`own`), when any other op
/// holds it; for a received one, when one of this replica's own ops does. A coordinate only
/// received ops hold is history, and is shared.
fn coordinate_refused(conn: &Connection, op: &Op, own: bool) -> bool {
    let sql = if own {
        "SELECT 1 FROM ops WHERE lamport = ?1 AND site = ?2 AND op_id <> ?3"
    } else {
        "SELECT 1 FROM ops WHERE lamport = ?1 AND site = ?2 AND op_id <> ?3 AND provenance = 'own'"
    };
    conn.query_row(sql, params![op.lamport, op.site, op.op_id], |_| Ok(()))
        .optional()
        .unwrap()
        .is_some()
}

/// Rebuild the coordinate index without its uniqueness, inside the caller's transaction — the shape
/// [`schema::ensure_op_coordinate_index`] gives a log that holds a collision.
fn degrade_coordinate_index(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute_batch(
        "DROP INDEX IF EXISTS ops_lamport_site;
         CREATE INDEX ops_lamport_site ON ops(lamport, site);",
    )
}

/// The log's high-water mark — the one number a clock is seeded and refreshed from (6j6v.m19v):
/// the highest Lamport number within [`MAX_LAMPORT`](crate::model::MAX_LAMPORT), capped at
/// [`CLOCK_CEILING`](crate::model::CLOCK_CEILING) as any received op is, or this replica's OWN
/// highest op if that lies above it.
///
/// The second term is what keeps a replica writing once a received op has pushed it to the
/// ceiling: its own ops then climb past the ceiling, and the next write — in this handle or in a
/// sibling process — must mint above THEM, not at the ceiling again. It reads `provenance = 'own'`
/// rather than `site`, because a received op can claim this replica's site but never its
/// provenance, which only a local append records (6j6v.pzkb). Both terms are index lookups: a
/// range on the leading column of `ops_lamport_site`, and the partial `ops_own_lamport`.
/// The third term is the BASE's clock floor (6j6v.0cfa): a replica that started from a based image
/// holds no ops below its position, so the log cannot tell it where the clock stood — and a clock
/// seeded at 0 beside a register at 900 makes every first write lose, silently, which spec §3 calls
/// a correctness bug rather than a slow start. The floor is written capped (see
/// [`Store::load_image`]), so reading it needs no second bound. It sits HERE, in the one function a
/// clock is seeded and refreshed from, so the open seed and the per-write refresh cannot drift
/// apart — and it reads as 0 on every store that has no base.
/// The marker beside the database at `path`, when the workspace moved to NoCentralDB (NXS-84). A
/// marker this release cannot read is an error: a workspace that says it moved is never opened as
/// if it had not.
fn moved_marker(path: &str) -> rusqlite::Result<Option<crate::moved::Moved>> {
    let Some(dir) = Path::new(path).parent() else {
        return Ok(None);
    };
    crate::moved::Moved::read(dir).map_err(|msg| refused(rusqlite::ffi::SQLITE_ERROR, msg))
}

/// A handled SQLite error carrying `msg`, the shape the skew gate's refusal has.
fn refused(code: std::os::raw::c_int, msg: String) -> rusqlite::Error {
    rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), Some(msg))
}

/// A connection to an existing database file that cannot write it: no CREATE, so a missing file is
/// an error rather than a new one; and `query_only`. Not `SQLITE_OPEN_READ_ONLY`, which fails on a
/// WAL file whose `-shm` is gone (the purge's read-only open in `crates/server` does the same).
///
/// **A WAL that is there stays as it is**: when the file has one, the connection does not
/// checkpoint on close, which would move its pages into `db.sqlite`. When it has none, the close
/// does checkpoint — an empty log, so nothing moves — because that is what removes the `-wal` and
/// `-shm` files the read itself made, and leaves the directory as it found it.
fn read_only_connection(path: &str) -> rusqlite::Result<Connection> {
    use rusqlite::OpenFlags;
    let had_wal = Path::new(&format!("{path}-wal")).exists();
    let conn = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_WRITE
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )?;
    conn.execute_batch("PRAGMA busy_timeout=5000;")?;
    if had_wal {
        conn.set_db_config(
            rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE,
            true,
        )?;
    }
    conn.execute_batch("PRAGMA query_only = ON;")?;
    Ok(conn)
}

fn high_water_mark(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row(
        "SELECT MAX(
             COALESCE((SELECT MIN(MAX(lamport), ?2) FROM ops WHERE lamport <= ?1), 0),
             COALESCE((SELECT MAX(lamport) FROM ops WHERE provenance = 'own' AND lamport <= ?1), 0),
             COALESCE((SELECT clock FROM log_base WHERE id = 1), 0))",
        [crate::model::MAX_LAMPORT, crate::model::CLOCK_CEILING],
        |r| r.get(0),
    )
}

/// The `log_base` row, when this database has one (6j6v.0cfa). `Ok(None)` also for a database whose
/// table predates the row — the table is baseline DDL, so every store this build opens has it.
fn log_base(conn: &Connection) -> rusqlite::Result<Option<crate::image::LogBase>> {
    conn.query_row(
        "SELECT relay_position, clock, residue_count, anchor, dropped, dropped_digest
         FROM log_base WHERE id = 1",
        [],
        |r| {
            Ok(crate::image::LogBase {
                relay_position: r.get(0)?,
                clock: r.get(1)?,
                residue_count: r.get(2)?,
                anchor: r.get(3)?,
                dropped: r.get(4)?,
                dropped_digest: r.get(5)?,
            })
        },
    )
    .optional()
}

impl Drop for Store {
    /// Touch the local-write marker ONCE per process, and only when something was actually
    /// emitted. Best-effort by design: the marker is a scheduling hint for the sync daemon,
    /// never a correctness input — a failed touch costs at most a slightly later push pass, so
    /// it must never turn a successful write into an error.
    fn drop(&mut self) {
        if !self.emitted_local {
            return;
        }
        if let Some(path) = &self.write_marker {
            touch_marker_no_follow(path);
        }
    }
}

/// Best-effort empty-file touch that REFUSES to follow a symlink at `path` (review finding
/// Integrity #1, PR #263): plain `std::fs::write` follows symlinks, so a symlink pre-placed at
/// `<dir>/last-write` (e.g. by a cloned repo) would turn every ordinary `nxf`/`nxm`/`nxc` write
/// into a truncate of whatever it points at — an arbitrary-file-write primitive triggered by
/// routine use. `write_atomic` (`crates/nxs::workspaces`) is the usual fix for this class of bug,
/// but this marker is written from `crates/foundation`, which `nxs` depends ON — reaching back
/// into `nxs` for it would invert the crate layering. The marker is a single always-empty file
/// touched from `Drop` (no meaningful content, no atomic-rename dance needed), so `O_NOFOLLOW` on
/// a direct open is the proportionate fix, mirroring `daemon.rs`'s `DaemonLock::acquire` (same
/// "hold/touch a fixed path directly" shape as opposed to the temp+rename writers).
///
/// `cfg(unix)` only: `O_NOFOLLOW` has no portable non-unix equivalent, so the fallback there is
/// the previous unguarded `fs::write` (no regression on those targets, which had no protection
/// before this fix either).
#[cfg(unix)]
fn touch_marker_no_follow(path: &Path) {
    use std::os::unix::fs::OpenOptionsExt;
    // Best-effort: any failure (including "it's a symlink", which is the attack this guards
    // against) is swallowed, exactly like the `fs::write` it replaces — see the rationale on
    // `Drop::drop` above.
    let _ = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .truncate(true)
        .custom_flags(nofollow::O_NOFOLLOW)
        .open(path);
}

#[cfg(not(unix))]
fn touch_marker_no_follow(path: &Path) {
    let _ = std::fs::write(path, b"");
}

/// The `O_NOFOLLOW` raw flag value, per-platform. Not exposed by `std`, and `libc` is not (and
/// should not become, for one flag) a dependency of this crate — these are the values every libc
/// implementation defines in `<fcntl.h>` for the given platform, stable ABI constants rather than
/// something that needs a crate to look up.
#[cfg(unix)]
mod nofollow {
    #[cfg(any(target_os = "linux", target_os = "android"))]
    pub const O_NOFOLLOW: i32 = 0o400_000;
    #[cfg(any(
        target_os = "macos",
        target_os = "ios",
        target_os = "freebsd",
        target_os = "openbsd",
        target_os = "netbsd",
        target_os = "dragonfly"
    ))]
    pub const O_NOFOLLOW: i32 = 0x0100;
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::sync::Arc;

    /// A test reducer that folds any op of its domain into a `demo` table and counts folds — a
    /// minimal product over the substrate, enough to exercise the registry + op-log mechanics.
    struct DemoReducer {
        folds: Arc<AtomicUsize>,
    }
    impl Reducer for DemoReducer {
        fn domain(&self) -> &'static str {
            "demo"
        }
        fn is_foldable(&self, op: &Op) -> bool {
            op.target_kind == "demo"
        }
        fn changes(&self, op: &Op) -> Vec<crate::change::Change> {
            self.folds.fetch_add(1, Ordering::SeqCst);
            vec![crate::change::Change::put(
                "demo",
                crate::change::cells([("id", op.target_id.as_str().into())]),
                Vec::new(),
            )]
        }
        fn clear_views(&self, conn: &Connection) {
            conn.execute_batch("DELETE FROM demo").unwrap();
        }
    }

    /// The demo reducer's one view. A reducer only describes changes, so the table it folds into
    /// exists before the first op does — as every product's views do.
    fn demo_table(s: &Store) {
        s.connection()
            .execute_batch("CREATE TABLE IF NOT EXISTS demo(id TEXT PRIMARY KEY)")
            .unwrap();
    }

    /// The tally reducer's register: one LWW value per id.
    fn tally_change(op: &Op) -> crate::change::Change {
        use crate::change::{cells, Change, Version, Wins};
        Change::register(
            "tally",
            cells([("id", op.target_id.as_str().into())]),
            cells([("v", op.value.clone().into())]),
            ("v_l", "v_s"),
            Version {
                lamport: op.lamport,
                site: op.site,
            },
            Wins::Higher,
        )
    }

    fn demo_op(op_id: &str, kind: &str, domain: &str) -> Op {
        Op {
            op_id: op_id.into(),
            lamport: 1,
            site: 9,
            domain: domain.into(),
            target_kind: kind.into(),
            target_id: "d.1".into(),
            field: "x".into(),
            op_type: "set".into(),
            value: None,
            author: "u".into(),
            wall_clock: String::new(),
            key_id: None,
            sig: None,
        }
    }

    /// The log is append-only BY CONSTRUCTION, not by the absence of a path that deletes (nxf
    /// 6j6v.hehx #3). A test over today's maintenance paths cannot see tomorrow's — "a later
    /// compaction job would pass every test today" — so the database refuses the deletion itself,
    /// whoever issues it.
    #[test]
    fn the_log_refuses_to_lose_an_op_whoever_asks() {
        let mut s = Store::open_in_memory(1);
        s.apply(std::slice::from_ref(&demo_op("o1", "demo", "demo")));
        let err = s
            .connection()
            .execute("DELETE FROM ops WHERE op_id='o1'", [])
            .expect_err("deleting an op must be refused");
        assert!(err.to_string().contains("append-only"), "{err}");
        // …and a REPLACE, which removes the row it replaces without a delete trigger unless the
        // connection has recursive triggers on (review of PR #487, Integrity #6).
        let err = s
            .connection()
            .execute(
                "INSERT OR REPLACE INTO ops(op_id, lamport, site, target_kind, target_id, field,
                                            op_type) VALUES ('o1', 99, 9, 'demo', 'x', 'x', 'set')",
                [],
            )
            .expect_err("replacing an op must be refused");
        assert!(err.to_string().contains("append-only"), "{err}");
        assert_eq!(s.op_count(), 1, "and the op is still there");
    }

    /// What an op IS never changes: its id (the dedup key), its `(lamport, site)` coordinate (its
    /// place in the CRDT order) and its author (attribution cannot be rewritten after the fact).
    /// The two maintenance rewrites that exist — the prefix remap and the legacy `belongs_to`
    /// migration — touch only the target and value columns, and must keep working.
    #[test]
    fn an_ops_identity_coordinate_and_author_never_change() {
        let mut s = Store::open_in_memory(1);
        s.apply(std::slice::from_ref(&demo_op("o1", "demo", "demo")));
        for set in ["op_id='o2'", "lamport=7", "site=8", "author='mallory'"] {
            let err = s
                .connection()
                .execute(&format!("UPDATE ops SET {set} WHERE op_id='o1'"), [])
                .expect_err(set);
            assert!(err.to_string().contains("never change"), "{set}: {err}");
        }
        s.connection()
            .execute(
                "UPDATE ops SET target_kind='edge', target_id='x', field='present', \
                 op_type='add', value=NULL WHERE op_id='o1'",
                [],
            )
            .expect("the shape a maintenance rewrite changes stays writable");
    }

    #[test]
    fn appends_and_dedups_ops_in_the_log() {
        let mut s = Store::open_in_memory(1);
        let op = demo_op("o1", "demo", "demo");
        s.apply(std::slice::from_ref(&op));
        s.apply(std::slice::from_ref(&op)); // idempotent union: same op_id, no growth
        assert_eq!(s.op_count(), 1, "the log is an idempotent union by op_id");
    }

    #[test]
    fn dispatches_fold_to_the_reducer_registered_for_the_op_domain() {
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        let deferred = s.apply(std::slice::from_ref(&demo_op("o1", "demo", "demo")));
        assert!(deferred.is_empty(), "the demo reducer folded its op");
        assert_eq!(folds.load(Ordering::SeqCst), 1, "fold reached the reducer");
    }

    #[test]
    fn an_op_with_no_registered_reducer_is_stored_not_folded() {
        // §7: an op in a domain the substrate has no reducer for is kept in the log (resurface
        // stays possible) but not materialized — never dropped, never panicked on.
        let mut s = Store::open_in_memory(1);
        let deferred = s.apply(std::slice::from_ref(&demo_op("o1", "demo", "nobody")));
        assert_eq!(deferred.len(), 1, "unknown domain defers");
        assert_eq!(s.op_count(), 1, "but the op IS persisted");
    }

    #[test]
    fn emit_appends_a_local_op_and_advances_the_clock() {
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        assert_eq!(s.clock(), 1, "lamport advanced once per emitted op");
        assert_eq!(folds.load(Ordering::SeqCst), 1, "the local op was folded");
    }

    #[test]
    fn every_emitted_op_carries_an_author() {
        // Invariant 1 (6j6v.xsf3): attribution is stamped at append, so it is readable off the
        // log itself — the property the E4 auth slice authenticates and the audit trail rests on.
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit("demo", "demo", "d.1", "x", "set", None, "alice");
        let ops = s.export();
        assert_eq!(ops.len(), 1);
        assert_eq!(ops[0].author, "alice", "the author rode the append");
    }

    #[test]
    #[should_panic(expected = "op author must not be blank")]
    fn emitting_a_blank_author_is_refused() {
        // Invariant 1 (6j6v.xsf3): an unattributed op is unrepairable — the log is append-only,
        // so there is no later write that can say who did this. Fail at the append instead.
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit("demo", "demo", "d.1", "x", "set", None, "   ");
    }

    #[test]
    fn merging_a_foreign_op_never_rewrites_or_refuses_its_author() {
        // The mirror of the append guard: `apply` is the MERGE path, and §7 forbids dropping a
        // foreign op. So the guard deliberately does not extend here — a peer's op keeps the
        // author the peer stamped, verbatim, whatever it is. Rejecting on merge would trade a
        // forward-compat guarantee for an enforcement the merge path cannot make anyway: until
        // E4 signs ops, `author` is self-declared either way, so refusing a blank one would buy
        // nothing and lose an op.
        let mut s = Store::open_in_memory(1);
        let mut op = demo_op("o1", "demo", "nobody");
        op.author = "peer-with-its-own-rules".into();
        s.apply(std::slice::from_ref(&op));
        assert_eq!(s.export()[0].author, "peer-with-its-own-rules");

        // Including a BLANK one — the case the local append asserts against. It is stored, not
        // refused (review finding Test Quality #4, PR #311: the comment claimed this, nothing
        // asserted it).
        let mut blank = demo_op("o2", "demo", "nobody");
        // Its own coordinate: `demo_op` stamps every op `(1, 9)`, and two ops from ONE site cannot
        // share one — the log refuses that outright since 6j6v.fc5p. The fixture, not the case
        // under test: what is being pinned here is the AUTHOR the merge path keeps.
        blank.lamport = 2;
        blank.author = "   ".into();
        s.apply(std::slice::from_ref(&blank));
        let stored = s.export();
        assert_eq!(stored.len(), 2, "the blank-authored foreign op was kept");
        assert_eq!(
            stored.iter().find(|o| o.op_id == "o2").unwrap().author,
            "   ",
            "verbatim — the merge path neither rewrites nor rejects a peer's author"
        );
    }

    #[test]
    fn data_version_is_stable_across_own_commits() {
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        let v0 = s.data_version().unwrap();
        s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        assert_eq!(
            s.data_version().unwrap(),
            v0,
            "own commits never bump data_version"
        );
    }

    #[test]
    fn apply_advances_the_clock_past_foreign_ops() {
        let mut s = Store::open_in_memory(1);
        let mut op = demo_op("o1", "demo", "nobody");
        op.lamport = 42;
        s.apply(std::slice::from_ref(&op));
        // A subsequent local op must beat the merged-in lamport.
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit("demo", "demo", "d.2", "x", "set", None, "u");
        assert_eq!(s.clock(), 43, "local op beats the highest observed lamport");
    }

    // ---- 6j6v.m19v: a foreign lamport past the bound is kept, but inert ------------------------

    /// A foreign op whose lamport sits past [`MAX_LAMPORT`](crate::model::MAX_LAMPORT) — the
    /// shape a hostile writer at a relay that authenticates nobody can plant — used to park the
    /// clock where the next local `+ 1` overflowed: a panic in a debug build, a wrap to `i64::MIN`
    /// in a release build, after which every local write lost every compare. §7 forbids dropping
    /// the op, so it is KEPT — in the log, reported like any other op this store did not fold —
    /// and it neither folds nor moves the clock.
    #[test]
    fn a_foreign_op_past_the_lamport_bound_is_kept_but_neither_folds_nor_moves_the_clock() {
        let folds = Arc::new(AtomicUsize::new(0));
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        for (n, lamport) in [crate::model::MAX_LAMPORT + 1, i64::MAX]
            .into_iter()
            .enumerate()
        {
            let mut hostile = demo_op(&format!("hostile-{n}"), "demo", "demo");
            hostile.target_id = format!("d.hostile.{n}");
            hostile.lamport = lamport;
            let not_folded = s.apply(std::slice::from_ref(&hostile));
            assert_eq!(
                not_folded,
                vec![hostile],
                "reported as not taken into the views"
            );
        }
        assert_eq!(s.op_count(), 3, "both are kept in the log (§7)");
        assert_eq!(folds.load(Ordering::SeqCst), 1, "only the local op folded");
        assert_eq!(demo_count(&s), 1, "no view row for either");
        assert_eq!(s.clock(), 1, "and the clock did not move");

        s.emit("demo", "demo", "d.2", "x", "set", None, "u");
        assert_eq!(
            s.clock(),
            2,
            "the next local write neither panics nor wraps"
        );

        s.refold();
        assert_eq!(demo_count(&s), 2, "a refold does not fold them either");
    }

    /// The attack moved to the bound: an op ON [`MAX_LAMPORT`](crate::model::MAX_LAMPORT) folds, and
    /// if it moved the clock there, every later local op would land above the bound and be inert — a
    /// frozen board. So a received op moves the clock only to
    /// [`CLOCK_CEILING`](crate::model::CLOCK_CEILING), and local writes go on folding from there.
    #[test]
    fn an_op_on_the_bound_folds_but_moves_the_clock_only_to_the_ceiling() {
        use crate::model::{CLOCK_CEILING, MAX_LAMPORT};
        let (mut s, _) = tally_store(1);
        let edge = tally_op("edge", "t.edge", "planted", MAX_LAMPORT, 9);
        assert!(s.apply(std::slice::from_ref(&edge)).is_empty(), "folded");
        assert_eq!(s.clock(), CLOCK_CEILING);
        s.emit(
            "tally",
            "tally",
            "t.mine",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        assert_eq!(s.clock(), CLOCK_CEILING + 1);
        assert!(
            tally_rows(&s)
                .iter()
                .any(|r| r.0 == "t.mine" && r.1 == "mine"),
            "the local write after it folded: the board is not frozen"
        );
    }

    /// The price of the ceiling, pinned so it stays a stated one: an op between the ceiling and the
    /// bound keeps winning its ONE field against later local writes. It can pin that field — it
    /// cannot stop any other write from landing.
    #[test]
    fn an_op_between_the_ceiling_and_the_bound_pins_its_one_field() {
        use crate::model::MAX_LAMPORT;
        let (mut s, _) = tally_store(1);
        s.apply(&[tally_op("pin", "t.1", "planted", MAX_LAMPORT, 9)]);
        s.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        s.emit(
            "tally",
            "tally",
            "t.2",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        let rows = tally_rows(&s);
        assert_eq!(
            rows[0].1, "planted",
            "the pinned field keeps the planted value"
        );
        assert_eq!(rows[1].1, "mine", "every other field takes local writes");
    }

    /// A received op may claim this replica's site, on the very coordinate `tick` hands out next
    /// once the clock sits at the ceiling. The local write steps over it instead of colliding — the
    /// log would refuse the coordinate, and the write must not be lost or panic.
    #[test]
    fn a_received_op_squatting_the_next_local_coordinate_is_stepped_over() {
        use crate::model::CLOCK_CEILING;
        let (mut s, _) = tally_store(1);
        s.apply(&[
            tally_op("push", "t.9", "x", CLOCK_CEILING, 9),
            tally_op("squat-1", "t.8", "x", CLOCK_CEILING + 1, 1),
            tally_op("squat-2", "t.8", "x", CLOCK_CEILING + 2, 1),
        ]);
        assert_eq!(s.clock(), CLOCK_CEILING);
        s.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        let mine = s
            .export()
            .into_iter()
            .find(|o| o.target_id == "t.1")
            .unwrap();
        assert_eq!((mine.lamport, mine.site), (CLOCK_CEILING + 3, 1));
        assert_eq!(coordinate_collisions(&s), 0);
    }

    /// However LONG the squatted run, the local write jumps past it in one step (review of PR #489,
    /// Integrity #1): a relay-level writer can plant any number of ops on this replica's site, and a
    /// retry per op would hold the exclusive write lock for as long as it liked. The run here is
    /// placed straight into the log — building it through `apply` would verify thousands of
    /// signatures just to set the stage. What is counted is the insert attempts on `ops` the write
    /// PREPARES (SQLite's authorizer runs once per statement prepared, and each attempt prepares its
    /// own): two — the collision and the free coordinate — however long the run, where a retry per
    /// number would prepare one per squatted op.
    #[test]
    fn a_long_squatted_run_is_jumped_in_one_step() {
        use crate::model::CLOCK_CEILING;
        const RUN: i64 = 5_000;
        let (mut s, _) = tally_store(1);
        s.apply(&[tally_op("push", "t.9", "x", CLOCK_CEILING, 9)]);
        let tx = s.connection().unchecked_transaction().unwrap();
        for n in 1..=RUN {
            tx.execute(
                "INSERT INTO ops(op_id, lamport, site, domain, target_kind, target_id, field,
                                 op_type, value, author, wall_clock)
                 VALUES (?1, ?2, 1, 'tally', 'tally', 't.8', 'v', 'set', 'x', 'u', '')",
                params![format!("squat-{n}"), CLOCK_CEILING + n],
            )
            .unwrap();
        }
        tx.commit().unwrap();
        let attempts = Arc::new(AtomicUsize::new(0));
        let counter = Arc::clone(&attempts);
        s.connection_mut()
            .authorizer(Some(move |ctx: rusqlite::hooks::AuthContext<'_>| {
                if matches!(
                    ctx.action,
                    rusqlite::hooks::AuthAction::Insert { table_name: "ops" }
                ) {
                    counter.fetch_add(1, Ordering::SeqCst);
                }
                rusqlite::hooks::Authorization::Allow
            }))
            .unwrap();
        s.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        s.connection_mut()
            .authorizer(
                None::<fn(rusqlite::hooks::AuthContext<'_>) -> rusqlite::hooks::Authorization>,
            )
            .unwrap();
        assert_eq!(
            attempts.load(Ordering::SeqCst),
            2,
            "one collision, one jump"
        );
        let mine = s
            .export()
            .into_iter()
            .find(|o| o.target_id == "t.1")
            .unwrap();
        assert_eq!((mine.lamport, mine.site), (CLOCK_CEILING + RUN + 1, 1));
        s.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("again".into()),
            "u",
        );
        assert_eq!(
            s.clock(),
            CLOCK_CEILING + RUN + 2,
            "and the clock stays past it"
        );
    }

    /// Once past the ceiling, the next write mints above this replica's OWN ops — in a sibling
    /// handle too, which only has the log to go by. A received op claiming this replica's site
    /// high above does not drag it along: the own high-water mark reads `provenance = 'own'`, which
    /// only a local append records.
    #[test]
    fn past_the_ceiling_the_clock_follows_this_replicas_own_ops_and_nothing_that_claims_them() {
        use crate::model::{CLOCK_CEILING, MAX_LAMPORT};
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        let path = path.to_str().unwrap();
        let mut a = Store::open(path, 1).unwrap();
        a.connection()
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        a.register_reducer(Box::new(TallyReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        a.apply(&[
            tally_op("push", "t.9", "x", MAX_LAMPORT, 9),
            tally_op("claims-our-site", "t.8", "x", MAX_LAMPORT - 5, 1),
        ]);
        a.emit("tally", "tally", "t.1", "v", "set", Some("1".into()), "u");
        a.emit("tally", "tally", "t.1", "v", "set", Some("2".into()), "u");
        assert_eq!(a.clock(), CLOCK_CEILING + 2);

        let b = Store::open(path, 1).unwrap();
        assert_eq!(
            b.clock(),
            CLOCK_CEILING + 2,
            "a sibling seeds from this replica's own ops"
        );
    }

    /// **A write that cannot take the lock returns the lock, it does not panic** (nxf 6j6v.3eqa).
    /// Measured on 2026-10-25: an `nxc send` panicked on "database is locked" while a build held the
    /// board, and left a thread behind with no message in it. The fallible write gives the caller
    /// the error with nothing written, and the same handle writes again once the lock is gone.
    #[test]
    fn a_write_that_cannot_take_the_lock_returns_the_error_and_writes_nothing() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        let path = path.to_str().unwrap();
        let mut s = Store::open(path, 1).unwrap();
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.connection()
            .execute_batch("PRAGMA busy_timeout=20")
            .unwrap();
        let holder = Connection::open(path).unwrap();
        holder.execute_batch("BEGIN IMMEDIATE").unwrap();

        let refused = s.try_emit("demo", "demo", "d.1", "x", "set", None, "u");
        let e = refused.expect_err("the lock is held by another connection");
        assert_eq!(
            e.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy),
            "the error is the lock: {e}"
        );
        let owned = s.try_emit_owned("demo", "demo", "d-", "x", "set", None, "u");
        assert!(owned.is_err(), "the owned write is refused the same way");

        holder.execute_batch("ROLLBACK").unwrap();
        assert_eq!(
            s.op_count(),
            0,
            "nothing was written while the lock was held"
        );
        s.try_emit("demo", "demo", "d.1", "x", "set", None, "u")
            .expect("the same handle writes once the lock is gone");
        assert_eq!(s.op_count(), 1);
    }

    /// A log that already holds such an op — pulled by a build before this fix, or by any process
    /// before this handle opened — does not seed the clock with it either: the seed at open and the
    /// refresh under the write lock both read the high-water mark of the FOLDABLE log.
    #[test]
    fn a_reopened_log_holding_a_hostile_lamport_still_mints_above_its_real_ops() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        let path = path.to_str().unwrap();
        {
            let mut s = Store::open(path, 1).unwrap();
            demo_table(&s);
            s.register_reducer(Box::new(DemoReducer {
                folds: Arc::new(AtomicUsize::new(0)),
            }));
            s.emit("demo", "demo", "d.1", "x", "set", None, "u");
            let mut hostile = demo_op("hostile", "demo", "demo");
            hostile.lamport = i64::MAX;
            s.apply(std::slice::from_ref(&hostile));
        }
        let mut s = Store::open(path, 1).unwrap();
        assert_eq!(s.clock(), 1, "the seed at open skips it");
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit("demo", "demo", "d.2", "x", "set", None, "u");
        assert_eq!(s.clock(), 2, "and so does the refresh at emit");
    }

    /// A store that took such an op over the wire can still be imaged, and the image loads: the
    /// image keeps what the wire keeps, and holds it just as inert. Refusing it instead (as the
    /// image did while only its own path was bounded) would let one planted op make every snapshot
    /// of a board unloadable.
    #[test]
    fn a_store_holding_a_hostile_lamport_images_and_loads_with_the_op_inert() {
        let (mut src, _) = tally_store(1);
        src.emit("tally", "tally", "t.1", "x", "set", Some("1".into()), "u");
        let mut hostile = src.export().pop().unwrap();
        hostile.op_id = "hostile".into();
        hostile.site = 9;
        hostile.value = Some("planted".into());
        hostile.lamport = i64::MAX;
        src.apply(std::slice::from_ref(&hostile));
        let image = src.image().unwrap();

        let (mut dst, _) = tally_store(2);
        dst.load_image(&image).expect("the image loads");
        assert_eq!(dst.op_count(), 2, "the op came across with the log");
        assert_eq!(tally_rows(&src)[0].1, "1", "the source never folded it");
        assert_eq!(
            tally_rows(&dst),
            tally_rows(&src),
            "and neither did the load"
        );
        assert_eq!(dst.clock(), 1, "nor did it seed the clock");
        dst.emit("tally", "tally", "t.1", "x", "set", Some("2".into()), "u");
        assert_eq!(dst.clock(), 2);
    }

    // ---- folded-through watermark + refold-when-behind (aye.36) ----------------

    /// Number of rows the demo reducer has materialized (0 if it never folded — its table may not
    /// exist yet).
    fn demo_count(s: &Store) -> i64 {
        s.connection()
            .query_row("SELECT COUNT(*) FROM demo", [], |r| r.get(0))
            .unwrap_or(0)
    }

    /// Append a demo op straight into the log, BYPASSING `ingest` — i.e. it lands unfolded and
    /// without advancing any watermark. Models a foundation-only sync pull that moved the shared
    /// op-log but did not fold this product's views (aye.36).
    fn append_out_of_band(s: &Store, op_id: &str, target_id: &str) {
        s.connection()
            .execute(
                "INSERT INTO ops
                   (op_id, lamport, site, domain, target_kind, target_id, field, op_type, value, author, wall_clock)
                 VALUES (?1, 1, 9, 'demo', 'demo', ?2, 'x', 'set', NULL, 'u', '')",
                params![op_id, target_id],
            )
            .unwrap();
    }

    #[test]
    fn refold_if_behind_folds_ops_that_landed_out_of_band() {
        // The multi-device case: a pull appended ops to the shared log without this store's reducer
        // folding them. Opening the product store refolds the log into the views once — the
        // folded-through watermark sits behind the log's max rowid, so the open detects it.
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.refold_if_behind("demo").unwrap(); // bind the views key; an empty log has nothing to refold
        assert_eq!(s.folded_through("demo"), 0, "fresh log → watermark at 0");

        append_out_of_band(&s, "o1", "d.1");
        assert_eq!(demo_count(&s), 0, "the out-of-band op is not yet folded");

        s.refold_if_behind("demo").unwrap();
        assert_eq!(
            demo_count(&s),
            1,
            "refold-on-open materialized the out-of-band op"
        );
        assert_eq!(
            folds.load(Ordering::SeqCst),
            1,
            "the reducer folded it once"
        );
        assert_eq!(
            s.folded_through("demo"),
            1,
            "the watermark advanced to the log's max rowid"
        );
    }

    #[test]
    fn force_refold_folds_a_skipped_op_the_watermark_already_passed() {
        // The view-schema-bump case (nexus-chat M2 §7): a prior binary could not fold an op shape,
        // so it stayed unfolded — but the prior binary refolded everything else and advanced the
        // watermark PAST it. Now the reducer understands the shape, yet refold_if_behind is a no-op
        // (caught up). force_refold must still resurface it.
        let mut s = Store::open_in_memory(1);
        // Phase 1 — "prior binary": no reducer registered, so the op is unfoldable. The out-of-band
        // op lands, then refold_if_behind advances the watermark to the log boundary WITHOUT folding.
        append_out_of_band(&s, "o1", "d.1");
        s.refold_if_behind("demo").unwrap();
        assert_eq!(
            s.folded_through("demo"),
            1,
            "watermark advanced past the op"
        );
        assert_eq!(
            demo_count(&s),
            0,
            "…but the op is unfolded (no reducer yet)"
        );

        // Phase 2 — "upgraded binary": the reducer now understands the shape.
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.refold_if_behind("demo").unwrap();
        assert_eq!(
            demo_count(&s),
            0,
            "refold_if_behind is a no-op — max rowid == folded_through, the bug M2 §7 warns about"
        );

        s.force_refold("demo").unwrap();
        assert_eq!(
            demo_count(&s),
            1,
            "force_refold resurfaces the previously-skipped op"
        );
        assert_eq!(
            s.folded_through("demo"),
            1,
            "the watermark is (re)bound at the log boundary"
        );
    }

    #[test]
    fn emit_unfolded_writes_a_durable_op_that_materializes_nothing() {
        // The shape the judging migration's once-per-stream mark needs (nxf 6j6v.9yaj): durable in
        // the log, carried over the sync wire, and a row in nobody's view.
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.emit_unfolded(
            "demo",
            "not-demo",
            "d.1",
            "mark",
            "set",
            Some("v".into()),
            "alice",
        );

        assert_eq!(folds.load(Ordering::SeqCst), 0, "no reducer folded it");
        assert_eq!(s.export().len(), 1, "and it is in the durable log");
        assert_eq!(s.export()[0].value.as_deref(), Some("v"));
        // A refold does not resurface it either — this build understands the shape and declines it.
        s.refold();
        assert_eq!(folds.load(Ordering::SeqCst), 0);
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "emit_unfolded must build an op no registered reducer folds")]
    fn emit_unfolded_refuses_an_op_a_reducer_actually_folds() {
        // PR #289 review, Test Quality #3: the misuse guard was never exercised. It is the mirror
        // of `emit`'s own assert, and it is what makes the "materializes nothing" claim above a
        // guarantee rather than a coincidence of today's `is_foldable`.
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit_unfolded("demo", "demo", "d.1", "x", "set", None, "alice");
    }

    #[cfg(debug_assertions)]
    #[test]
    #[should_panic(expected = "emit must only build fresh, foldable ops")]
    fn emit_refuses_an_op_no_reducer_folds() {
        // The other direction of the same pair — a product writing through an unregistered reducer
        // is the case `emit`'s assert has always been for, and it stays loud.
        let mut s = Store::open_in_memory(1);
        s.emit("demo", "demo", "d.1", "x", "set", None, "alice");
    }

    #[test]
    fn refold_if_behind_is_a_noop_once_caught_up() {
        // "otherwise reads stay O(1)": a re-open with no new ops must NOT refold.
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        append_out_of_band(&s, "o1", "d.1");
        s.refold_if_behind("demo").unwrap();
        assert_eq!(folds.load(Ordering::SeqCst), 1, "first open catches up");

        s.refold_if_behind("demo").unwrap();
        s.refold_if_behind("demo").unwrap();
        assert_eq!(
            folds.load(Ordering::SeqCst),
            1,
            "no needless refold while the watermark is current"
        );
    }

    #[test]
    fn the_folded_through_watermark_is_per_store_id() {
        // flow and memory fold the SAME shared log into different views; each tracks its own
        // progress, so a store that is caught up must not stop a sibling store from refolding.
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        append_out_of_band(&s, "o1", "d.1");

        s.refold_if_behind("flow").unwrap();
        let after_flow = folds.load(Ordering::SeqCst);
        assert_eq!(
            after_flow, 1,
            "the first store id refolds the out-of-band op"
        );
        s.refold_if_behind("flow").unwrap();
        assert_eq!(
            folds.load(Ordering::SeqCst),
            after_flow,
            "flow is now current"
        );

        // A DIFFERENT store id carries its own (still-zero) watermark → it is behind and refolds.
        s.refold_if_behind("memory").unwrap();
        assert!(
            folds.load(Ordering::SeqCst) > after_flow,
            "a second store id tracks its own watermark, independent of the first"
        );
        assert_eq!(
            s.folded_through("flow"),
            s.folded_through("memory"),
            "both ids end caught up to the same log boundary"
        );
    }

    #[test]
    fn a_locally_emitted_op_advances_the_bound_watermark() {
        // emit folds inline; the bound watermark must advance with it, so the next open sees itself
        // current (the single-device path stays O(1), no refold).
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.refold_if_behind("demo").unwrap(); // bind
        s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        s.emit("demo", "demo", "d.2", "x", "set", None, "u");
        assert_eq!(
            folds.load(Ordering::SeqCst),
            2,
            "both local ops folded inline"
        );
        assert_eq!(
            s.folded_through("demo"),
            2,
            "the watermark tracks the local appends"
        );

        s.refold_if_behind("demo").unwrap();
        assert_eq!(
            folds.load(Ordering::SeqCst),
            2,
            "locally-emitted ops already advanced the watermark — no refold on the next open"
        );
    }

    #[test]
    fn applied_foreign_ops_advance_the_bound_watermark() {
        // The flow store that nxs sync drives applies foreign ops; its watermark must advance so a
        // later flow open does not refold what it already folded on the pull.
        let mut s = Store::open_in_memory(1);
        let folds = Arc::new(AtomicUsize::new(0));
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: folds.clone(),
        }));
        s.refold_if_behind("demo").unwrap(); // bind
        s.apply(std::slice::from_ref(&demo_op("o1", "demo", "demo")));
        assert_eq!(
            folds.load(Ordering::SeqCst),
            1,
            "the applied op folded inline"
        );

        s.refold_if_behind("demo").unwrap();
        assert_eq!(
            folds.load(Ordering::SeqCst),
            1,
            "apply advanced the watermark — no refold on the next open"
        );
    }

    #[test]
    fn concurrent_opens_of_a_fresh_db_do_not_race_the_migration() {
        // #9e9t: two+ connections opening a freshly-created db AT THE SAME TIME (the change
        // watcher's re-arm racing a same-path recreate's own open, or `nxf init` racing a watching
        // app) must all succeed. Without an atomic migrate, each reads `user_version = 0` before any
        // has stamped, so each runs `ALTER TABLE ops ADD COLUMN domain` and every loser hits
        // "duplicate column name: domain". Repeated over fresh dbs to make the narrow window reliable.
        use std::sync::{Arc, Barrier};
        let tmp = tempfile::TempDir::new().unwrap();
        for i in 0..25 {
            let path = tmp.path().join(format!("db{i}.sqlite"));
            let p = path.to_string_lossy().into_owned();
            let n = 6;
            let barrier = Arc::new(Barrier::new(n));
            let handles: Vec<_> = (0..n)
                .map(|_| {
                    let p = p.clone();
                    let b = Arc::clone(&barrier);
                    std::thread::spawn(move || {
                        b.wait(); // release all opens together, into the migration
                        Store::open(&p, 1).map(|_| ())
                    })
                })
                .collect();
            for h in handles {
                h.join()
                    .unwrap()
                    .expect("a concurrent open must not race the schema migration");
            }
        }
    }

    // ---- local-write marker (n4dn) -----------------------------------------------------

    #[test]
    fn a_local_emit_touches_the_write_marker_when_the_store_is_dropped() {
        let tmp = tempfile::TempDir::new().unwrap();
        let db = tmp.path().join("db.sqlite");
        let marker = tmp.path().join("last-write");
        {
            let mut s = Store::open(db.to_str().unwrap(), 1).unwrap();
            demo_table(&s);
            s.register_reducer(Box::new(DemoReducer {
                folds: Arc::new(AtomicUsize::new(0)),
            }));
            s.emit("demo", "demo", "d.1", "x", "set", None, "u");
            assert!(!marker.exists(), "touched on drop, not on every emit");
        }
        assert!(marker.exists(), "the daemon's write signal");
    }

    #[test]
    fn a_store_that_only_merged_foreign_ops_leaves_no_marker() {
        // A pull folds through `apply`, never `emit` — so the daemon's own pass cannot nudge
        // itself into a loop.
        let tmp = tempfile::TempDir::new().unwrap();
        let db = tmp.path().join("db.sqlite");
        let marker = tmp.path().join("last-write");
        {
            let mut s = Store::open(db.to_str().unwrap(), 1).unwrap();
            demo_table(&s);
            s.register_reducer(Box::new(DemoReducer {
                folds: Arc::new(AtomicUsize::new(0)),
            }));
            s.apply(std::slice::from_ref(&demo_op("o1", "demo", "demo")));
        }
        assert!(!marker.exists());
    }

    #[test]
    fn an_in_memory_store_has_no_marker_to_touch() {
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        drop(s); // must not panic and must not write anywhere
    }

    #[cfg(unix)]
    #[test]
    fn drop_refuses_a_pre_placed_symlink_at_the_write_marker_and_leaves_its_target_untouched() {
        // Review finding Integrity #1 (PR #263): a symlink planted at `<dir>/last-write` (e.g. by
        // a cloned repo) must not be followed by the drop-time marker touch — mirrors
        // `daemon.rs`'s `the_lock_refuses_a_pre_placed_symlink_and_leaves_its_target_untouched`,
        // which is the same "direct open on a fixed path" shape (as opposed to the
        // `write_atomic` temp+rename writers' symlink tests).
        use std::os::unix::fs::symlink;
        let tmp = tempfile::TempDir::new().unwrap();
        let db = tmp.path().join("db.sqlite");
        let marker = tmp.path().join("last-write");

        let outside = tmp.path().join("precious.txt");
        std::fs::write(&outside, b"PRECIOUS").unwrap();
        symlink(&outside, &marker).unwrap();

        {
            let mut s = Store::open(db.to_str().unwrap(), 1).unwrap();
            demo_table(&s);
            s.register_reducer(Box::new(DemoReducer {
                folds: Arc::new(AtomicUsize::new(0)),
            }));
            s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        } // drop attempts the touch here

        assert_eq!(
            std::fs::read(&outside).unwrap(),
            b"PRECIOUS",
            "the symlink target is never opened, truncated, or written through"
        );
        assert!(
            std::fs::symlink_metadata(&marker).unwrap().is_symlink(),
            "the symlink itself is left exactly as planted, not replaced"
        );
    }

    // ---- 6j6v.fc5p: the clock is the replica's, not the handle's -------------------------------

    /// The unit-level statement of the bug's mechanism: a SECOND handle over the same file writes,
    /// and the first handle — already open, never told — must still mint above it. Two handles in
    /// one process are the same divergence two processes have (each `Store` owns its own connection
    /// and its own in-memory clock); the two-process proof this cannot fake lives in
    /// `crates/cli/tests/lamport_clock_two_process.rs`.
    #[test]
    fn a_handle_mints_above_what_a_sibling_handle_wrote_after_it_opened() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("db.sqlite");
        let path = path.to_str().unwrap();

        let folds = Arc::new(AtomicUsize::new(0));
        let mut long_lived = Store::open(path, 7).unwrap();
        demo_table(&long_lived);
        long_lived.register_reducer(Box::new(DemoReducer {
            folds: Arc::clone(&folds),
        }));
        long_lived.emit("demo", "demo", "d.1", "x", "set", None, "u");
        let first = long_lived.clock();

        // A sibling handle over the SAME file, same replica — the shape a `nxc reply` subprocess
        // has beside a long-lived `Engine`. It writes three ops the long-lived handle never sees.
        {
            let mut sibling = Store::open(path, 7).unwrap();
            demo_table(&sibling);
            sibling.register_reducer(Box::new(DemoReducer {
                folds: Arc::clone(&folds),
            }));
            for i in 0..3 {
                sibling.emit("demo", "demo", &format!("s.{i}"), "x", "set", None, "u");
            }
            assert_eq!(sibling.clock(), first + 3);
        }

        long_lived.emit("demo", "demo", "d.2", "x", "set", None, "u");
        assert_eq!(
            long_lived.clock(),
            first + 4,
            "the long-lived handle mints ABOVE the sibling's ops, not on top of them"
        );
        assert_eq!(
            coordinate_collisions(&long_lived),
            0,
            "and no two ops share a (lamport, site) coordinate"
        );
    }

    /// The net under the clock: the log itself refuses a coordinate a different op already holds,
    /// and `apply` reports the refusal instead of letting `INSERT OR IGNORE` pass it off as a
    /// re-delivery. Reachable only when two replicas share a `site_id` — forged here directly,
    /// because 63 bits of ULID entropy make it unreachable between real replicas.
    #[test]
    fn a_foreign_op_on_a_taken_coordinate_is_refused_and_reported() {
        let mut s = Store::open_in_memory(1);
        demo_table(&s);
        s.register_reducer(Box::new(DemoReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        s.emit("demo", "demo", "d.1", "x", "set", None, "u");
        let mine = s.export().pop().unwrap();

        // Same coordinate, different op — what a replica sharing our site would ship.
        let impostor = Op {
            op_id: "forged-op-id".into(),
            target_id: "d.2".into(),
            ..mine.clone()
        };
        let not_taken = s.apply(std::slice::from_ref(&impostor));
        assert_eq!(
            not_taken.len(),
            1,
            "the refusal is reported, not swallowed as a re-delivery"
        );
        assert_eq!(not_taken[0].op_id, "forged-op-id");
        assert_eq!(s.op_count(), 1, "and the log kept the coordinate's owner");

        // A genuine re-delivery of an op already held stays the silent no-op it should be.
        assert!(
            s.apply(std::slice::from_ref(&mine)).is_empty(),
            "the idempotent union is untouched by the distinction"
        );
    }

    /// A log written before 6j6v.fc5p, received by a FRESH replica (6j6v.htz7): two ops of ONE
    /// foreign site on one `(lamport, site)`. The source keeps both — its index is not unique — so
    /// the replica keeps both too, and shows the source's board: neither is refused, and the index
    /// takes the shape that log calls for, as an image does on load.
    #[test]
    fn a_fresh_replica_keeps_both_ops_of_a_historical_same_site_collision() {
        let (mut fresh, _) = tally_store(9);
        assert_eq!(coordinate_index_shape(fresh.connection()), Some(true));
        let not_folded = fresh.apply(&[
            tally_op("x1", "a", "first", 4, 1),
            tally_op("x2", "b", "second", 4, 1),
        ]);
        assert!(
            not_folded.is_empty(),
            "both ops were taken in and folded: {not_folded:?}"
        );
        assert_eq!(
            fresh.op_count(),
            2,
            "the second op of the pair is not dropped"
        );
        assert_eq!(
            tally_rows(&fresh),
            [
                ("a".to_string(), "first".to_string(), 4, 1),
                ("b".to_string(), "second".to_string(), 4, 1)
            ]
        );
        assert_eq!(
            coordinate_index_shape(fresh.connection()),
            Some(false),
            "the index is degraded, as on the source"
        );
        // A re-delivery of either is still the silent no-op of an idempotent union.
        assert!(fresh
            .apply(&[tally_op("x2", "b", "second", 4, 1)])
            .is_empty());
        assert_eq!(fresh.op_count(), 2);
    }

    /// The tie-break between the two ops of such a pair, when they write the SAME register: the one
    /// the log holds FIRST wins, at ingest and on every refold. That is what the source shows — it
    /// folded them in the order it appended them, which is the order it pushes them (`rowid`), so
    /// every replica pulling its stream receives them in that order too. An equal version beats
    /// nothing, so the second arrival leaves the register alone; the refold reads the log in
    /// `(lamport, site, rowid)` order and lands on the same value.
    #[test]
    fn of_two_ops_on_one_coordinate_the_one_the_log_holds_first_wins_and_a_refold_agrees() {
        // Ordered so that op_id order and log order disagree — a tie-break on op_id would pick "b".
        let pair = [
            tally_op("x9", "a", "held-first", 4, 1),
            tally_op("x1", "a", "held-second", 4, 1),
        ];
        let (mut fresh, _) = tally_store(9);
        fresh.apply(&pair);
        assert_eq!(fresh.op_count(), 2);
        assert_eq!(tally_rows(&fresh)[0].1, "held-first");
        fresh.refold();
        assert_eq!(
            tally_rows(&fresh)[0].1,
            "held-first",
            "a refold reads the pair in log order and agrees with the ingest"
        );
        let order: Vec<String> = fresh.export().into_iter().map(|o| o.op_id).collect();
        assert_eq!(order, ["x9", "x1"], "export carries the pair in log order");
    }

    /// The net is not given up for this replica's OWN coordinates: a received op on a coordinate
    /// one of this replica's own ops holds is still refused — that is two replicas sharing a site
    /// (or a forgery), never history — even once a historical collision has degraded the index.
    #[test]
    fn a_received_op_on_a_coordinate_an_own_op_holds_is_still_refused_on_a_degraded_log() {
        let (mut s, _) = tally_store(1);
        s.apply(&[
            tally_op("h1", "z", "one", 2, 5),
            tally_op("h2", "y", "two", 2, 5),
        ]);
        assert_eq!(coordinate_index_shape(s.connection()), Some(false));
        s.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        let mine = s
            .export()
            .into_iter()
            .find(|o| o.target_id == "t.1")
            .unwrap();
        let impostor = Op {
            op_id: "forged".into(),
            target_id: "t.2".into(),
            ..mine.clone()
        };
        let refused = s.apply(std::slice::from_ref(&impostor));
        assert_eq!(refused.len(), 1, "the refusal is reported");
        assert!(!s.holds_op("forged"), "and the log kept its own op alone");
    }

    /// On a degraded log the local write still steps over a coordinate a received op squats — the
    /// UNIQUE index that used to refuse it is gone there, so the step-over cannot rest on it.
    #[test]
    fn a_squatted_local_coordinate_is_stepped_over_on_a_degraded_log_too() {
        use crate::model::CLOCK_CEILING;
        let (mut s, _) = tally_store(1);
        s.apply(&[
            tally_op("h1", "z", "one", 2, 5),
            tally_op("h2", "y", "two", 2, 5),
            tally_op("push", "t.9", "x", CLOCK_CEILING, 9),
            tally_op("squat-1", "t.8", "x", CLOCK_CEILING + 1, 1),
        ]);
        assert_eq!(coordinate_index_shape(s.connection()), Some(false));
        s.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        let mine = s
            .export()
            .into_iter()
            .find(|o| o.target_id == "t.1")
            .unwrap();
        assert_eq!((mine.lamport, mine.site), (CLOCK_CEILING + 2, 1));
    }

    /// A fresh log gets the coordinate index as UNIQUE. Pinned because everything above rests on
    /// it: without the uniqueness there is no net, and without `lamport` LEADING it the per-op
    /// `MAX(lamport)` would be a table scan.
    #[test]
    fn a_fresh_log_gets_a_unique_coordinate_index_led_by_lamport() {
        let s = Store::open_in_memory(1);
        assert_eq!(coordinate_index_shape(s.connection()), Some(true));
        let cols: Vec<String> = s
            .connection()
            .prepare("SELECT name FROM pragma_index_info('ops_lamport_site') ORDER BY seqno")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .map(Result::unwrap)
            .collect();
        assert_eq!(cols, ["lamport", "site"]);
    }

    /// A log that ALREADY carries colliding coordinates — every board written before this fix may —
    /// still opens. It gets the same index without the uniqueness, because `CREATE UNIQUE INDEX`
    /// over such a log fails and a failure in the open path would brick exactly the workspaces that
    /// prove the bug. Degraded, not refused, and not silently identical either.
    #[test]
    fn a_log_that_already_collides_opens_with_the_index_degraded_not_unique() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("db.sqlite");
        let path = path.to_str().unwrap();
        {
            // Write the damage the way a pre-fix binary did: two ops, one coordinate. Done against
            // a raw connection because the fixed `Store` can no longer produce it.
            let store = Store::open(path, 1).unwrap();
            let conn = store.connection();
            conn.execute_batch("DROP INDEX ops_lamport_site").unwrap();
            for op_id in ["op-a", "op-b"] {
                conn.execute(
                    "INSERT INTO ops(op_id, lamport, site, domain, target_kind, target_id, field,
                                     op_type, value, author, wall_clock)
                     VALUES (?1, 51, 1, 'demo', 'demo', 'd.1', 'x', 'set', NULL, 'u', '')",
                    [op_id],
                )
                .unwrap();
            }
        }

        let reopened = Store::open(path, 1).expect("a damaged log still opens");
        assert_eq!(
            coordinate_index_shape(reopened.connection()),
            Some(false),
            "the index is there for the reads, without a uniqueness it cannot honestly claim"
        );
        assert_eq!(reopened.op_count(), 2, "and neither op was dropped");
        // The clock still recovers from the damaged log, so writing continues from above it.
        assert_eq!(reopened.clock(), 51);
    }

    /// How many `(lamport, site)` coordinates are held by more than one op — 0 is the invariant.
    fn coordinate_collisions(store: &Store) -> i64 {
        store
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM (SELECT 1 FROM ops GROUP BY lamport, site HAVING COUNT(*) > 1)",
                [],
                |r| r.get(0),
            )
            .unwrap()
    }

    /// `Some(true)` when `ops_lamport_site` exists and is UNIQUE, `Some(false)` when it exists
    /// degraded, `None` when it is absent.
    fn coordinate_index_shape(conn: &Connection) -> Option<bool> {
        conn.prepare(
            "SELECT \"unique\" FROM pragma_index_list('ops') WHERE name='ops_lamport_site'",
        )
        .unwrap()
        .query_map([], |r| r.get::<_, i64>(0))
        .unwrap()
        .next()
        .map(|v| v.unwrap() == 1)
    }

    #[test]
    fn open_sets_a_busy_timeout_so_a_locked_db_waits_not_fails() {
        // Review (#76u.7): the substrate open path (used by auto-init's `ensure_substrate_db`) must
        // set a busy_timeout, so a first start that momentarily races another writer on the SHARED
        // App-Data-Home board waits rather than failing instantly with "database is locked".
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("db.sqlite");
        let store = Store::open(path.to_str().unwrap(), 1).unwrap();
        let ms: i64 = store
            .connection()
            .query_row("PRAGMA busy_timeout", [], |r| r.get(0))
            .unwrap();
        assert_eq!(ms, 5000, "Store::open sets the 5s busy_timeout");
    }

    // ---- entering WAL (6j6v.nmn6) ---------------------------------------------------------------

    /// A new file in the rollback journal, and a second connection on it.
    fn rollback_file_with_a_second_connection() -> (tempfile::TempDir, Connection, Connection) {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("db.sqlite");
        let writer = Connection::open(&path).unwrap();
        writer.execute_batch("CREATE TABLE t(x);").unwrap();
        let opener = Connection::open(&path).unwrap();
        (tmp, writer, opener)
    }

    fn journal_mode(conn: &Connection) -> String {
        conn.query_row("PRAGMA journal_mode", [], |r| r.get(0))
            .unwrap()
    }

    #[test]
    fn entering_wal_tries_again_after_it_met_another_connections_write_lock() {
        let (_tmp, writer, opener) = rollback_file_with_a_second_connection();
        writer.execute_batch("BEGIN IMMEDIATE").unwrap();
        let mut pauses = 0;
        enter_wal_within(&opener, Duration::from_secs(60), || {
            pauses += 1;
            writer.execute_batch("COMMIT").unwrap();
        })
        .expect("the switch goes through once the write lock is gone");
        assert_eq!(pauses, 1, "the first try met the lock, the second did not");
        assert_eq!(journal_mode(&opener), "wal");
    }

    #[test]
    fn entering_wal_gives_up_with_the_lock_error_once_its_budget_is_spent() {
        let (_tmp, writer, opener) = rollback_file_with_a_second_connection();
        writer.execute_batch("BEGIN IMMEDIATE").unwrap();
        let mut pauses = 0;
        let err = enter_wal_within(&opener, Duration::ZERO, || pauses += 1).unwrap_err();
        assert_eq!(
            err.sqlite_error_code(),
            Some(rusqlite::ErrorCode::DatabaseBusy),
            "the caller gets the lock error itself: {err}"
        );
        assert_eq!(pauses, 0, "a spent budget does not pause again");
    }

    #[test]
    fn entering_wal_does_not_retry_an_error_that_waiting_cannot_cure() {
        let tmp = tempfile::TempDir::new().unwrap();
        let path = tmp.path().join("not-a-db");
        std::fs::write(
            &path,
            "this file is not a sqlite database, and never will be",
        )
        .unwrap();
        let conn = Connection::open(&path).unwrap();
        let mut pauses = 0;
        let err = enter_wal_within(&conn, Duration::from_secs(60), || pauses += 1).unwrap_err();
        assert_eq!(
            err.sqlite_error_code(),
            Some(rusqlite::ErrorCode::NotADatabase),
            "{err}"
        );
        assert_eq!(pauses, 0);
    }

    #[test]
    fn entering_wal_on_a_file_already_in_wal_is_quiet_under_a_write_lock() {
        let (_tmp, writer, opener) = rollback_file_with_a_second_connection();
        enter_wal(&writer).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE").unwrap();
        // Read the file once, as every store open has done by the time it gets here.
        let _ = journal_mode(&opener);
        let mut pauses = 0;
        enter_wal_within(&opener, Duration::from_secs(60), || pauses += 1).unwrap();
        assert_eq!(
            pauses, 0,
            "there is nothing to switch, so nothing to wait for"
        );
    }

    // ---- images (6j6v.mxt2) ------------------------------------------------------------------

    /// A product in miniature for the image tests: one LWW register per id, keep-if-beats on
    /// `(lamport, site)` like every real register, a table created up front (a real product creates
    /// its views at open) and a fold counter — the counter is how a test tells "the views were
    /// taken" from "the views were folded again".
    struct TallyReducer {
        folds: Arc<AtomicUsize>,
    }
    impl Reducer for TallyReducer {
        fn domain(&self) -> &'static str {
            "tally"
        }
        fn is_foldable(&self, op: &Op) -> bool {
            op.target_kind == "tally"
        }
        fn changes(&self, op: &Op) -> Vec<crate::change::Change> {
            self.folds.fetch_add(1, Ordering::SeqCst);
            vec![tally_change(op)]
        }
        fn view_tables(&self) -> &'static [&'static str] {
            &["tally"]
        }
    }

    fn tally_store(site: i64) -> (Store, Arc<AtomicUsize>) {
        let mut s = Store::open_in_memory(site);
        s.connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        let folds = Arc::new(AtomicUsize::new(0));
        s.register_reducer(Box::new(TallyReducer {
            folds: folds.clone(),
        }));
        s.refold_if_behind("tally").unwrap();
        (s, folds)
    }

    fn tally_op(op_id: &str, id: &str, value: &str, lamport: i64, site: i64) -> Op {
        Op {
            op_id: op_id.into(),
            lamport,
            site,
            domain: "tally".into(),
            target_kind: "tally".into(),
            target_id: id.into(),
            field: "v".into(),
            op_type: "set".into(),
            value: Some(value.into()),
            author: "u".into(),
            wall_clock: String::new(),
            key_id: None,
            sig: None,
        }
    }

    fn tally_rows(s: &Store) -> Vec<(String, String, i64, i64)> {
        let mut stmt = s
            .connection()
            .prepare("SELECT id, v, v_l, v_s FROM tally ORDER BY id")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    fn rowids(s: &Store) -> Vec<(i64, String)> {
        let mut stmt = s
            .connection()
            .prepare("SELECT rowid, op_id FROM ops ORDER BY rowid")
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .unwrap()
            .map(Result::unwrap)
            .collect()
    }

    /// A source with history: a register overwritten, one written late into the past, a foreign
    /// op of another domain the tally reducer does not fold.
    fn source() -> Store {
        let (mut s, _) = tally_store(1);
        s.apply(&[
            tally_op("t1", "a", "one", 1, 1),
            tally_op("t2", "b", "two", 2, 2),
            tally_op("t3", "a", "three", 5, 2),
            tally_op("t4", "a", "late", 3, 1), // loses to t3: written into the past
            demo_op("d1", "demo", "demo"),
        ]);
        s
    }

    #[test]
    fn an_image_carries_the_log_with_its_rowids_and_the_views_without_a_single_fold() {
        let mut src = source();
        let image = src.image().unwrap();
        assert_eq!(image.op_count(), 5);
        assert_eq!(image.views_of.as_deref(), Some("tally"));

        let (mut dst, folds) = tally_store(9);
        let loaded = dst.load_image(&image).unwrap();
        assert_eq!(loaded, crate::image::Loaded::Views);
        assert_eq!(
            folds.load(Ordering::SeqCst),
            0,
            "the views were TAKEN, not refolded"
        );
        assert_eq!(dst.export(), src.export(), "the same log");
        assert_eq!(rowids(&dst), rowids(&src), "…in the same rowid order");
        assert_eq!(tally_rows(&dst), tally_rows(&src), "the same views");
        assert_eq!(dst.folded_through("tally"), src.folded_through("tally"));
        assert_eq!(
            dst.clock(),
            5,
            "the clock stands past every op it now holds"
        );

        // …and it is an ordinary replica from here on: a later op folds on top as it would have
        // at the source, and a refold of its own log changes nothing.
        let later = tally_op("t5", "b", "five", 6, 3);
        dst.apply(std::slice::from_ref(&later));
        src.apply(std::slice::from_ref(&later));
        assert_eq!(tally_rows(&dst), tally_rows(&src));
        let before = tally_rows(&dst);
        dst.refold();
        assert_eq!(tally_rows(&dst), before);
    }

    #[test]
    fn an_image_another_engine_folded_is_folded_again_from_the_log_it_brought() {
        let src = source();
        let mut image = src.image().unwrap();
        image.engine = "0.0.1".into();
        let (mut dst, folds) = tally_store(9);
        let loaded = dst.load_image(&image).unwrap();
        assert_eq!(
            loaded,
            crate::image::Loaded::Refolded(crate::image::RefoldReason::OtherEngine {
                written_by: "0.0.1".into()
            })
        );
        assert!(folds.load(Ordering::SeqCst) > 0, "folded from the log");
        assert_eq!(tally_rows(&dst), tally_rows(&src), "to the same state");
        assert_eq!(dst.folded_through("tally"), dst.max_op_rowid());
    }

    /// The other reasons views are not taken — each one a real way two stores differ.
    #[test]
    fn views_are_taken_only_on_a_full_match() {
        use crate::image::{Loaded, RefoldReason};
        let src = source();
        type Tamper = Box<dyn Fn(&mut crate::image::Image)>;
        let cases: [(Tamper, RefoldReason); 6] = [
            (
                Box::new(|i| i.schema_version += 1),
                RefoldReason::OtherSchema {
                    written_at: schema::SCHEMA_VERSION + 1,
                },
            ),
            (
                Box::new(|i| {
                    let mut extra = i.views[0].clone();
                    extra.name = "tally_extra".into();
                    i.views.push(extra);
                }),
                RefoldReason::OtherViews,
            ),
            (
                Box::new(|i| i.schema_version -= 1),
                RefoldReason::OtherSchema {
                    written_at: schema::SCHEMA_VERSION - 1,
                },
            ),
            (
                Box::new(|i| i.views_of = Some("flow".into())),
                RefoldReason::OtherViews,
            ),
            (
                Box::new(|i| i.views[0].name = "other".into()),
                RefoldReason::OtherViews,
            ),
            (
                Box::new(|i| {
                    i.views.clear();
                    i.views_of = None;
                }),
                RefoldReason::NoViews,
            ),
        ];
        for (tamper, reason) in cases {
            let mut image = src.image().unwrap();
            tamper(&mut image);
            let (mut dst, _) = tally_store(9);
            assert_eq!(dst.load_image(&image).unwrap(), Loaded::Refolded(reason));
            assert_eq!(tally_rows(&dst), tally_rows(&src));
        }
    }

    #[test]
    fn a_store_that_already_holds_ops_refuses_an_image_and_keeps_what_it_had() {
        let image = source().image().unwrap();
        let (mut dst, _) = tally_store(9);
        dst.apply(&[tally_op("mine", "z", "own", 1, 9)]);
        let err = dst.load_image(&image).unwrap_err();
        assert!(
            matches!(err, crate::image::ImageError::NotEmpty { ops: 1 }),
            "{err}"
        );
        assert_eq!(dst.op_count(), 1);
        assert_eq!(tally_rows(&dst).len(), 1);
    }

    #[test]
    fn an_image_from_a_database_a_newer_nxs_locked_is_refused_by_name() {
        let mut image = source().image().unwrap();
        image.min_compatible = schema::SCHEMA_VERSION + 1;
        let (mut dst, _) = tally_store(9);
        let err = dst.load_image(&image).unwrap_err();
        assert!(err.to_string().contains("upgrade nxs"), "{err}");
        assert_eq!(dst.op_count(), 0, "nothing was written");
    }

    /// A log written before 6j6v.fc5p can hold two ops on one coordinate. A fresh store's UNIQUE
    /// index would refuse the second — so the image rebuilds the index in the shape that log calls
    /// for, and the replica holds exactly what its source held.
    #[test]
    fn an_image_whose_log_holds_a_duplicate_coordinate_loads_whole() {
        let (mut src, _) = tally_store(1);
        src.connection()
            .execute_batch(
                "DROP INDEX ops_lamport_site; CREATE INDEX ops_lamport_site ON ops(lamport, site);",
            )
            .unwrap();
        src.apply(&[
            tally_op("x1", "a", "first", 4, 1),
            tally_op("x2", "b", "second", 4, 1),
        ]);
        assert_eq!(src.op_count(), 2, "the pre-fc5p shape, reproduced");
        let (mut dst, _) = tally_store(9);
        dst.load_image(&src.image().unwrap()).unwrap();
        assert_eq!(dst.export(), src.export());
        let unique: i64 = dst
            .connection()
            .query_row(
                "SELECT \"unique\" FROM pragma_index_list('ops') WHERE name='ops_lamport_site'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unique, 0, "the index took the shape its log calls for");

        // And a clean log keeps the net: its index comes back UNIQUE.
        let (mut clean, _) = tally_store(8);
        clean.load_image(&source().image().unwrap()).unwrap();
        let unique: i64 = clean
            .connection()
            .query_row(
                "SELECT \"unique\" FROM pragma_index_list('ops') WHERE name='ops_lamport_site'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(unique, 1);
    }

    /// Views that were behind their own log where the image was taken catch up on load, rather
    /// than leaving this handle behind until its next open.
    #[test]
    fn views_behind_their_log_catch_up_as_they_load() {
        let src = source();
        let mut image = src.image().unwrap();
        image.folded_through = 0;
        image.views[0].rows.clear();
        let (mut dst, _) = tally_store(9);
        dst.load_image(&image).unwrap();
        assert_eq!(tally_rows(&dst), tally_rows(&src));
        assert_eq!(dst.folded_through("tally"), dst.max_op_rowid());
    }

    /// A database created long ago keeps columns its engine no longer writes — the additive rule
    /// never drops one, and the real manufakt.io board still carries `items.belongs_to` from before
    /// parenthood moved onto edges. The engine that took the image never reads such a column, so a
    /// store of the same engine takes the views without it. The other way round is not safe: a
    /// column the TARGET has and the image lacks is one this engine reads and the image cannot fill,
    /// so those views are folded again.
    #[test]
    fn a_column_the_engine_no_longer_writes_is_left_behind_and_a_missing_one_means_refold() {
        use crate::image::{Cell, Loaded, RefoldReason};
        let src = source();
        let mut legacy = src.image().unwrap();
        legacy.views[0].columns.push("belongs_to".into());
        for row in &mut legacy.views[0].rows {
            row.push(Cell::Text("stale".into()));
        }
        let (mut dst, folds) = tally_store(9);
        assert_eq!(dst.load_image(&legacy).unwrap(), Loaded::Views);
        assert_eq!(folds.load(Ordering::SeqCst), 0);
        assert_eq!(tally_rows(&dst), tally_rows(&src));

        let mut short = src.image().unwrap();
        let at = short.views[0]
            .columns
            .iter()
            .position(|c| c == "v_s")
            .unwrap();
        short.views[0].columns.remove(at);
        for row in &mut short.views[0].rows {
            row.remove(at);
        }
        let (mut dst, _) = tally_store(9);
        assert_eq!(
            dst.load_image(&short).unwrap(),
            Loaded::Refolded(RefoldReason::OtherViews)
        );
        assert_eq!(tally_rows(&dst), tally_rows(&src));
    }

    /// Every way a crafted (or buggy) image could put into the log what the engine later reads back
    /// as something else (review of PR #487, Integrity #1). Each is refused before a single row is
    /// written — the alternative was a panic AFTER the commit, and a store no open could read.
    ///
    /// A lamport outside `0..=MAX_LAMPORT` is no longer among them (6j6v.m19v): it reads back as
    /// the integer it is, and the store holds such an op inert instead of folding it or seeding the
    /// clock with it — the same thing the wire path does, see
    /// `a_store_holding_a_hostile_lamport_images_and_loads_with_the_op_inert`.
    #[test]
    fn an_image_the_log_could_not_be_read_back_from_is_refused_whole() {
        use crate::image::{Cell, ImageError};
        let good = source().image().unwrap();
        let col = |name: &str| good.ops.columns.iter().position(|c| c == name).unwrap();
        type Break = Box<dyn Fn(&mut crate::image::Image)>;
        let (lamport, author, op_id, rowid) =
            (col("lamport"), col("author"), col("op_id"), col("rowid"));
        let cases: [(&str, Break); 5] = [
            (
                "a lamport stored as text",
                Box::new(move |i| i.ops.rows[0][lamport] = Cell::Text("7".into())),
            ),
            (
                "a NULL author",
                Box::new(move |i| i.ops.rows[0][author] = Cell::Null),
            ),
            (
                "an op id twice",
                Box::new(move |i| {
                    let first = i.ops.rows[0][op_id].clone();
                    i.ops.rows[1][op_id] = first;
                }),
            ),
            (
                "rowids that do not rise",
                Box::new(move |i| i.ops.rows[1][rowid] = Cell::Integer(1)),
            ),
            (
                "a missing column",
                Box::new(move |i| {
                    i.ops.columns.remove(author);
                    for row in &mut i.ops.rows {
                        row.remove(author);
                    }
                }),
            ),
        ];
        for (what, crafted) in cases {
            let mut image = good.clone();
            crafted(&mut image);
            let (mut dst, _) = tally_store(9);
            let err = dst.load_image(&image).expect_err(what);
            assert!(matches!(err, ImageError::Malformed(_)), "{what}: {err}");
            assert_eq!(dst.op_count(), 0, "{what}: nothing written");
            assert_eq!(dst.export(), vec![], "{what}: and the store still reads");
        }

        // A view cell that does not fit its column's declared type — every reader `.unwrap()`s
        // the type the reducer wrote.
        let mut image = good.clone();
        let v_l = image.views[0]
            .columns
            .iter()
            .position(|c| c == "v_l")
            .unwrap();
        image.views[0].rows[0][v_l] = Cell::Text("nine".into());
        let (mut dst, _) = tally_store(9);
        let err = dst
            .load_image(&image)
            .expect_err("a text lamport in a view");
        assert!(matches!(err, ImageError::Malformed(_)), "{err}");
        assert_eq!(dst.op_count(), 0, "rolled back whole");
    }

    /// A failure in the middle of writing — here a view row the table's key refuses — takes the
    /// whole load back, the dropped coordinate index included.
    #[test]
    fn a_load_that_fails_midway_leaves_nothing_behind_not_even_a_missing_index() {
        let mut image = source().image().unwrap();
        let duplicate = image.views[0].rows[0].clone();
        image.views[0].rows.push(duplicate);
        let (mut dst, _) = tally_store(9);
        let err = dst.load_image(&image).expect_err("a view key twice");
        assert!(matches!(err, crate::image::ImageError::Storage(_)), "{err}");
        assert_eq!(dst.op_count(), 0);
        let unique: i64 = dst
            .connection()
            .query_row(
                "SELECT \"unique\" FROM pragma_index_list('ops') WHERE name='ops_lamport_site'",
                [],
                |r| r.get(0),
            )
            .expect("the index is back");
        assert_eq!(unique, 1, "and it is the UNIQUE one an empty log gets");
        dst.load_image(&source().image().unwrap())
            .expect("and a good image loads afterwards");
    }

    /// Rowids with gaps — a real log has them — come across as they are, and the watermark still
    /// names the same op on both sides.
    #[test]
    fn rowids_with_gaps_come_across_as_they_are() {
        use crate::image::Cell;
        let src = source();
        let mut image = src.image().unwrap();
        for row in &mut image.ops.rows {
            if let Cell::Integer(r) = &mut row[0] {
                *r *= 10;
            }
        }
        image.folded_through *= 10;
        let (mut dst, folds) = tally_store(9);
        assert_eq!(dst.load_image(&image).unwrap(), crate::image::Loaded::Views);
        assert_eq!(
            folds.load(Ordering::SeqCst),
            0,
            "no refold: the watermark matched"
        );
        let ids: Vec<i64> = rowids(&dst).into_iter().map(|(r, _)| r).collect();
        assert_eq!(ids, vec![10, 20, 30, 40, 50]);
        assert_eq!(dst.folded_through("tally"), 50);
        assert_eq!(tally_rows(&dst), tally_rows(&src));
    }

    /// On the refold path the image's views are never written, so a view row no op backs cannot
    /// survive the refold (keep-if-beats would not clear it).
    #[test]
    fn views_that_are_refolded_leave_no_row_of_their_own_behind() {
        use crate::image::Cell;
        let src = source();
        let mut image = src.image().unwrap();
        image.engine = "0.0.1".into();
        let mut ghost = image.views[0].rows[0].clone();
        ghost[0] = Cell::Text("ghost".into());
        image.views[0].rows.push(ghost);
        let (mut dst, _) = tally_store(9);
        dst.load_image(&image).unwrap();
        assert_eq!(tally_rows(&dst), tally_rows(&src), "no ghost row");
    }

    /// Column names are input: a name the target table does not have never reaches a statement.
    /// Here it also takes the place of a column the table needs, so the views cannot be taken —
    /// they are folded again from the log, and the log is untouched.
    #[test]
    fn a_view_column_name_reaches_no_statement_unless_the_table_has_it() {
        use crate::image::{Loaded, RefoldReason};
        let src = source();
        let mut image = src.image().unwrap();
        image.views[0].columns[1] = "v); DROP TABLE ops; --".into();
        let (mut dst, _) = tally_store(9);
        assert_eq!(
            dst.load_image(&image).unwrap(),
            Loaded::Refolded(RefoldReason::OtherViews)
        );
        assert_eq!(dst.export(), src.export(), "the log went in whole");
        assert_eq!(tally_rows(&dst), tally_rows(&src));
    }

    // ---- fold revision (6j6v.y3r4) -------------------------------------------------------------

    /// A register whose fold RULE depends on its revision: revision 0 stores the value as written,
    /// revision 1 in capitals. Two builds of one reducer, as two binaries on one file would be.
    struct Revised(i64);
    impl Reducer for Revised {
        fn domain(&self) -> &'static str {
            "tally"
        }
        fn is_foldable(&self, op: &Op) -> bool {
            op.target_kind == "tally"
        }
        fn changes(&self, op: &Op) -> Vec<crate::change::Change> {
            let mut change = tally_change(op);
            if self.0 > 0 {
                if let crate::change::Effect::Register { cells, .. } = &mut change.effect {
                    cells[0].1 = op.value.as_deref().map(str::to_uppercase).into();
                }
            }
            vec![change]
        }
        fn fold_revision(&self) -> i64 {
            self.0
        }
        fn view_tables(&self) -> &'static [&'static str] {
            &["tally"]
        }
    }

    fn revised_store(path: &str, revision: i64) -> Store {
        let mut s = Store::open(path, 1).unwrap();
        s.connection()
            .execute_batch(
                "CREATE TABLE IF NOT EXISTS tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        s.register_reducer(Box::new(Revised(revision)));
        s.refold_if_behind("tally").unwrap();
        s
    }

    fn tally_value(s: &Store, id: &str) -> Option<String> {
        s.connection()
            .query_row("SELECT v FROM tally WHERE id=?1", [id], |r| r.get(0))
            .optional()
            .unwrap()
            .flatten()
    }

    #[test]
    fn a_store_at_a_newer_fold_revision_rebuilds_its_views_once_on_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.db");
        let path = path.to_str().unwrap();
        {
            let mut old = revised_store(path, 0);
            old.emit("tally", "tally", "a", "v", "set", Some("low".into()), "u");
            assert_eq!(tally_value(&old, "a").as_deref(), Some("low"));
        }
        // A refold would NOT do this: the stored version equals the op's, so keep-if-beats leaves
        // the row as the old rule wrote it. Only clearing the view first gives the new rule a say.
        let new = revised_store(path, 1);
        assert_eq!(tally_value(&new, "a").as_deref(), Some("LOW"));
        assert_eq!(new.recorded_revision("tally"), (1, new.max_op_rowid()));
    }

    #[test]
    fn an_older_binary_writing_after_a_newer_one_is_caught_up_by_the_newer() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.db");
        let path = path.to_str().unwrap();
        drop(revised_store(path, 1));
        {
            // The older binary folds by its own rule and advances only what it knows about —
            // here the watermark it shares with every revision; the revision's mark stays put.
            let mut old = revised_store(path, 0);
            old.emit("tally", "tally", "b", "v", "set", Some("late".into()), "u");
            assert_eq!(tally_value(&old, "b").as_deref(), Some("late"));
            assert_eq!(
                old.recorded_revision("tally"),
                (1, 0),
                "the older binary moved neither"
            );
        }
        let new = revised_store(path, 1);
        assert_eq!(tally_value(&new, "b").as_deref(), Some("LATE"));
    }

    #[test]
    fn a_long_lived_handle_writing_after_an_older_binary_does_not_vouch_for_its_rows() {
        // Review of PR #22, Integrity #2, with two writers on one file at once: a newer handle
        // stays open while an older binary appends; the newer handle's next write must not carry
        // its revision's mark over the older binary's row, or no open would ever rebuild it.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.db");
        let path = path.to_str().unwrap();
        let mut new = revised_store(path, 1);
        new.emit("tally", "tally", "a", "v", "set", Some("first".into()), "u");
        {
            let mut old = revised_store(path, 0);
            old.emit(
                "tally",
                "tally",
                "b",
                "v",
                "set",
                Some("between".into()),
                "u",
            );
        }
        new.emit("tally", "tally", "c", "v", "set", Some("after".into()), "u");
        let (_, revision_through) = new.recorded_revision("tally");
        assert!(
            revision_through < new.max_op_rowid(),
            "the mark stopped before the older binary's row"
        );
        drop(new);
        let reopened = revised_store(path, 1);
        assert_eq!(tally_value(&reopened, "b").as_deref(), Some("BETWEEN"));
        assert_eq!(tally_value(&reopened, "c").as_deref(), Some("AFTER"));
    }

    #[test]
    fn a_store_at_an_older_revision_than_the_file_leaves_the_views_alone() {
        // The newer binary was here; an older one opening the file must not rebuild by its own
        // rules — it folds what it writes and leaves the catching up to the newer one.
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.db");
        let path = path.to_str().unwrap();
        {
            let mut new = revised_store(path, 1);
            new.emit("tally", "tally", "a", "v", "set", Some("x".into()), "u");
        }
        let old = revised_store(path, 0);
        assert_eq!(
            tally_value(&old, "a").as_deref(),
            Some("X"),
            "not rebuilt as lowercase"
        );
        assert_eq!(
            old.recorded_revision("tally").0,
            1,
            "the file stays at the newer revision"
        );
    }

    #[test]
    fn a_fresh_file_does_not_rebuild_on_its_next_open() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.db");
        let path = path.to_str().unwrap();
        {
            let mut s = revised_store(path, 1);
            s.emit("tally", "tally", "a", "v", "set", Some("x".into()), "u");
            s.connection()
                .execute(
                    "INSERT INTO tally(id, v, v_l, v_s) VALUES('marker', 'm', 0, 0)",
                    [],
                )
                .unwrap();
        }
        let s = revised_store(path, 1);
        assert_eq!(
            tally_value(&s, "marker").as_deref(),
            Some("m"),
            "no rebuild"
        );
    }

    #[test]
    fn a_caught_up_store_at_its_own_revision_does_not_rebuild() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("w.db");
        let path = path.to_str().unwrap();
        {
            let mut s = revised_store(path, 1);
            s.emit("tally", "tally", "a", "v", "set", Some("x".into()), "u");
        }
        // Planted where only a rebuild would remove it: an open that rebuilds clears it.
        {
            let s = Store::open(path, 1).unwrap();
            s.connection()
                .execute(
                    "INSERT INTO tally(id, v, v_l, v_s) VALUES('marker', 'm', 0, 0)",
                    [],
                )
                .unwrap();
        }
        let s = revised_store(path, 1);
        assert_eq!(
            tally_value(&s, "marker").as_deref(),
            Some("m"),
            "no rebuild"
        );
        assert_eq!(tally_value(&s, "a").as_deref(), Some("X"));
    }

    #[test]
    fn an_image_folded_at_another_revision_is_folded_again() {
        let (mut src, _) = tally_store(1);
        src.emit("tally", "tally", "a", "v", "set", Some("x".into()), "u");
        let mut image = src.image().unwrap();
        assert_eq!(image.fold_revision, 0);
        image.fold_revision = 3;
        let (mut dst, _) = tally_store(2);
        assert_eq!(
            dst.load_image(&image).unwrap(),
            crate::image::Loaded::Refolded(crate::image::RefoldReason::OtherRevision {
                written_at: 3
            })
        );
    }

    // ── Based images: state without the ops below a relay position (6j6v.0cfa) ──────────────

    /// A store with the tally views and nothing folded yet — what a based image starts.
    fn empty_tally_store(site: i64) -> (Store, Arc<AtomicUsize>) {
        let mut s = Store::open_in_memory(site);
        s.connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        let folds = Arc::new(AtomicUsize::new(0));
        s.register_reducer(Box::new(TallyReducer {
            folds: folds.clone(),
        }));
        (s, folds)
    }

    fn tally_base() -> Vec<crate::image::ViewBase> {
        vec![crate::image::ViewBase {
            of: "tally".to_string(),
            domain: "tally".to_string(),
            fold_revision: 0,
        }]
    }

    /// The dropped prefix is exactly what the views stand in for: an op a registered reducer folded
    /// is gone from the image, and the row it folded into is still there.
    #[test]
    fn a_based_image_drops_the_ops_its_views_already_stand_in_for() {
        let (mut s, _) = tally_store(1);
        s.apply(&[
            tally_op("a", "t.1", "x", 3, 2),
            tally_op("b", "t.2", "y", 4, 2),
        ]);
        let whole = s.image().unwrap();
        assert_eq!(whole.op_count(), 2, "the whole log, as format 1 carries it");
        let based = s.based_image(90, &[], tally_base()).unwrap();
        assert_eq!(
            based.op_count(),
            0,
            "every op was folded, so none is carried"
        );
        assert_eq!(based.base.as_ref().unwrap().residue, 0);
        assert_eq!(based.base.as_ref().unwrap().relay_position, 90);
        let rows: Vec<&crate::image::Table> =
            based.views.iter().filter(|t| t.name == "tally").collect();
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].rows.len(), 2, "both folded rows ride along");
    }

    /// **The correctness bug spec §3 names (L1).** A fresh replica started from a based image holds
    /// no ops to read a clock off, so without the carried floor its first write would mint at 1 and
    /// lose every compare against the state it just imported.
    #[test]
    fn a_replica_started_from_a_based_image_mints_above_the_clock_it_carries() {
        let (mut source, _) = tally_store(1);
        source.apply(&[tally_op("high", "t.1", "x", 900, 7)]);
        let based = source.based_image(90, &[], tally_base()).unwrap();
        assert_eq!(based.op_count(), 0, "no log to read a clock off");

        let (mut fresh, _) = empty_tally_store(2);
        fresh.load_image(&based).unwrap();
        assert_eq!(fresh.clock(), 900, "the clock stands at the carried floor");
        fresh.emit(
            "tally",
            "tally",
            "t.1",
            "v",
            "set",
            Some("mine".into()),
            "u",
        );
        let mine = fresh.export().into_iter().next().unwrap();
        assert_eq!(
            mine.lamport, 901,
            "the first local write beats the register the snapshot brought"
        );
        assert_eq!(
            tally_rows(&fresh),
            vec![("t.1".into(), "mine".into(), 901, 2)]
        );
    }

    /// A sibling process that only opens the file reads the same floor — the clock is seeded from
    /// `high_water_mark`, and the base is one of its terms.
    #[test]
    fn a_sibling_handle_on_a_based_file_seeds_its_clock_from_the_base() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        let path = path.to_str().unwrap();
        let (mut source, _) = tally_store(1);
        source.apply(&[tally_op("high", "t.1", "x", 900, 7)]);
        let based = source.based_image(90, &[], tally_base()).unwrap();

        let mut fresh = Store::open(path, 2).unwrap();
        fresh
            .connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        fresh.register_reducer(Box::new(TallyReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        fresh.load_image(&based).unwrap();
        drop(fresh);

        let sibling = Store::open(path, 2).unwrap();
        assert_eq!(sibling.clock(), 900);
        assert_eq!(
            sibling.log_base().unwrap(),
            crate::image::LogBase {
                relay_position: 90,
                clock: 900,
                residue_count: 0,
                anchor: None,
                dropped: 0,
                dropped_digest: String::new(),
            }
        );
        assert!(sibling.is_based());
    }

    /// An op no registered reducer folded is the residue: it rides along verbatim, because nothing
    /// in the views stands in for it.
    #[test]
    fn a_based_image_carries_the_ops_no_reducer_could_fold() {
        let (mut s, _) = tally_store(1);
        let mut unknown = tally_op("odd", "t.9", "z", 5, 2);
        unknown.target_kind = "something-else".into();
        s.apply(&[tally_op("a", "t.1", "x", 3, 2), unknown]);
        let based = s.based_image(90, &[], tally_base()).unwrap();
        assert_eq!(based.op_count(), 1, "the unfoldable op stays");
        assert_eq!(based.base.as_ref().unwrap().residue, 1);
        assert!(based.op_ids().contains("odd"));
        assert!(!based.op_ids().contains("a"));
    }

    /// A domain whose reducer is NOT registered keeps its whole log — nothing here folded it, so
    /// nothing here may drop it. That is what makes a half-registered exporter bigger, never lossy.
    #[test]
    fn a_based_image_keeps_every_op_of_a_domain_no_reducer_is_registered_for() {
        let (mut s, _) = tally_store(1);
        let mut foreign = tally_op("foreign", "t.7", "f", 6, 2);
        foreign.domain = "other".into();
        s.apply(&[tally_op("a", "t.1", "x", 3, 2), foreign]);
        let based = s.based_image(90, &[], tally_base()).unwrap();
        assert!(based.op_ids().contains("foreign"));
        assert_eq!(based.base.as_ref().unwrap().residue, 1);
    }

    /// A KEPT domain's ops ride along even though a reducer folded them (spec D9) — its product
    /// reads per-op provenance, not only its views.
    #[test]
    fn a_based_image_keeps_every_op_of_a_kept_domain() {
        let (mut s, _) = tally_store(1);
        s.apply(&[
            tally_op("a", "t.1", "x", 3, 2),
            tally_op("b", "t.2", "y", 4, 2),
        ]);
        let based = s.based_image(90, &["tally"], tally_base()).unwrap();
        assert_eq!(based.op_count(), 2, "a kept domain keeps its log");
        assert_eq!(
            based.base.as_ref().unwrap().residue,
            0,
            "kept is not the same as residue"
        );
        assert_eq!(
            based.base.as_ref().unwrap().kept_domains,
            vec!["tally".to_string()]
        );
    }

    /// The views of a based image are TAKEN, never folded again — so a reducer at another revision
    /// is a named refusal that writes nothing, not a refold of a log that is not there.
    #[test]
    fn a_based_import_refuses_views_folded_at_another_revision() {
        let (mut s, _) = tally_store(1);
        s.apply(&[tally_op("a", "t.1", "x", 3, 2)]);
        let based = s.based_image(90, &[], tally_base()).unwrap();

        let mut fresh = Store::open_in_memory(2);
        fresh
            .connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        fresh.register_reducer(Box::new(RevisedTally));
        let err = fresh.load_image(&based).unwrap_err();
        assert!(
            matches!(
                &err,
                crate::image::ImageError::NeedsRevision { of, domain, snapshot: 0, ours: Some(2) }
                    if of == "tally" && domain == "tally"
            ),
            "{err}"
        );
        assert_eq!(fresh.op_count(), 0, "a refusal writes nothing");
        assert!(tally_rows(&fresh).is_empty());
        assert!(!fresh.is_based());
    }

    /// A based image writes its views as they are, so the tables it names must be EXACTLY the ones
    /// this store folds into. One that also names a bookkeeping table — `view_watermarks` here, but
    /// `ops` or `log_base` the same way — would write past the typed log, the verdicts and the
    /// account. It is refused, and the store is left as it was.
    #[test]
    fn a_based_import_refuses_an_image_that_names_a_table_no_reducer_folds_into() {
        let (mut s, _) = tally_store(1);
        s.apply(&[tally_op("a", "t.1", "x", 3, 2)]);
        let mut based = s.based_image(90, &[], tally_base()).unwrap();
        let cell = |t: &str| crate::image::Cell::Text(t.to_string());
        based.views.push(crate::image::Table {
            name: "view_watermarks".to_string(),
            columns: [
                "store_id",
                "folded_through",
                "fold_revision",
                "revision_through",
            ]
            .map(String::from)
            .to_vec(),
            rows: vec![vec![
                cell("forged"),
                crate::image::Cell::Integer(1 << 40),
                crate::image::Cell::Integer(0),
                crate::image::Cell::Integer(1 << 40),
            ]],
        });

        let (mut fresh, _) = empty_tally_store(2);
        let err = fresh.load_image(&based).unwrap_err();
        assert!(
            matches!(&err, crate::image::ImageError::ViewsDiffer { carried, folded }
                if carried.contains(&"view_watermarks".to_string()) && folded == &["tally"]),
            "{err}"
        );
        let forged: i64 = fresh
            .connection()
            .query_row(
                "SELECT COUNT(*) FROM view_watermarks WHERE store_id = 'forged'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(forged, 0, "a refusal writes nothing");
        assert_eq!(fresh.op_count(), 0);
        assert!(tally_rows(&fresh).is_empty());
        assert!(!fresh.is_based());
    }

    /// A `log_base` that cannot be read is not a store that has none: answering "not based" would
    /// let a view rebuild empty what only the missing log could re-derive.
    #[test]
    #[should_panic(expected = "reading log_base")]
    fn an_unreadable_log_base_is_not_read_as_no_base() {
        let (s, _) = empty_tally_store(1);
        s.connection().execute_batch("DROP TABLE log_base").unwrap();
        let _ = s.log_base();
    }

    /// A store that registers no reducer for a domain whose views the image carries would serve
    /// those rows and never fold another of that domain's ops. It is refused by name — which is how
    /// an importer that forgot a product's reducer finds out before the state is on the floor.
    #[test]
    fn a_based_import_refuses_a_store_that_registers_no_reducer_for_a_carried_product() {
        let (mut s, _) = tally_store(1);
        s.apply(&[tally_op("a", "t.1", "x", 3, 2)]);
        let based = s.based_image(90, &[], tally_base()).unwrap();
        let mut bare = Store::open_in_memory(2);
        bare.connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        let err = bare.load_image(&based).unwrap_err();
        assert!(
            matches!(
                &err,
                crate::image::ImageError::NeedsRevision { ours: None, domain, .. }
                    if domain == "tally"
            ),
            "{err}"
        );
    }

    /// The paths that would REBUILD a based store's views refuse by name instead of emptying them —
    /// the rebuild's first act is a DELETE of what only the missing log could re-derive.
    #[test]
    fn a_based_store_refuses_a_view_rebuild_instead_of_emptying_its_views() {
        let (mut s, _) = tally_store(1);
        s.apply(&[tally_op("a", "t.1", "x", 3, 2)]);
        let based = s.based_image(90, &[], tally_base()).unwrap();
        let (mut fresh, _) = empty_tally_store(2);
        fresh.load_image(&based).unwrap();
        assert_eq!(tally_rows(&fresh).len(), 1);

        // The next release folds `tally` differently. On an ordinary store this rebuilds; here it
        // must refuse — and leave the row it would otherwise have deleted.
        fresh.reducers.clear();
        fresh.register_reducer(Box::new(RevisedTally));
        let err = fresh.refold_if_behind("tally").unwrap_err();
        assert!(
            matches!(
                &err,
                crate::image::NeedsHistory::Rebuild { of, recorded: 0, ours: 2, base: 90 }
                    if of == "tally"
            ),
            "{err}"
        );
        assert_eq!(
            tally_rows(&fresh).len(),
            1,
            "the refusal left the views as they were"
        );
        assert!(matches!(
            fresh.force_refold("tally").unwrap_err(),
            crate::image::NeedsHistory::Rebuild { .. }
        ));
        assert_eq!(tally_rows(&fresh).len(), 1);
    }

    /// A reducer at a revision above 0 that folds `tally`, with a view table of its own.
    struct RevisedTally;
    impl Reducer for RevisedTally {
        fn domain(&self) -> &'static str {
            "tally"
        }
        fn is_foldable(&self, op: &Op) -> bool {
            op.target_kind == "tally"
        }
        fn changes(&self, op: &Op) -> Vec<crate::change::Change> {
            vec![tally_change(op)]
        }
        fn fold_revision(&self) -> i64 {
            2
        }
        fn view_tables(&self) -> &'static [&'static str] {
            &["tally"]
        }
    }

    fn revised_tally_store(site: i64) -> Store {
        let mut s = Store::open_in_memory(site);
        s.connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        s.register_reducer(Box::new(RevisedTally));
        s
    }

    /// An ordinary reopen of a based store is NOT a rebuild: the import recorded this build's
    /// revision at the carried log's own boundary, so the open finds itself current.
    ///
    /// Held at a revision ABOVE zero, and with an op in the carried log, on purpose: at revision 0
    /// over an empty carried log every term of the rebuild test is zero, and a store that recorded
    /// no watermark at all would pass. Both numbers are what make the recorded row load-bearing.
    #[test]
    fn reopening_a_based_store_rebuilds_nothing() {
        let mut source = revised_tally_store(1);
        let mut unknown = tally_op("odd", "t.9", "z", 9, 2);
        unknown.target_kind = "something-else".into();
        source.apply(&[tally_op("a", "t.1", "x", 3, 2), unknown]);
        let based = source
            .based_image(
                90,
                &[],
                vec![crate::image::ViewBase {
                    of: "tally".to_string(),
                    domain: "tally".to_string(),
                    fold_revision: 2,
                }],
            )
            .unwrap();
        assert_eq!(based.op_count(), 1, "the residue rides along");

        let mut fresh = revised_tally_store(2);
        fresh.load_image(&based).unwrap();
        let boundary = based.max_rowid();
        assert!(boundary > 0);
        assert_eq!(
            fresh.recorded_revision("tally"),
            (2, boundary),
            "this build's revision, at the carried log's own boundary"
        );
        assert_eq!(fresh.folded_through("tally"), boundary);
        fresh.refold_if_behind("tally").unwrap();
        assert_eq!(tally_rows(&fresh), vec![("t.1".into(), "x".into(), 3, 2)]);
    }

    /// The other direction of the revision check: an image that carries no views for a product THIS
    /// build folds would leave it with no state and no log to fold one from.
    #[test]
    fn a_based_import_refuses_an_image_carrying_no_views_for_a_product_it_folds() {
        struct Ledger;
        impl Reducer for Ledger {
            fn domain(&self) -> &'static str {
                "ledger"
            }
            fn is_foldable(&self, _: &Op) -> bool {
                true
            }
            fn changes(&self, _: &Op) -> Vec<crate::change::Change> {
                Vec::new()
            }
            fn view_tables(&self) -> &'static [&'static str] {
                &["ledger"]
            }
        }
        let ledger_table = "CREATE TABLE ledger(id TEXT PRIMARY KEY)";
        let (mut source, _) = tally_store(1);
        source.connection().execute_batch(ledger_table).unwrap();
        source.register_reducer(Box::new(Ledger));
        source.apply(&[tally_op("a", "t.1", "x", 3, 2)]);
        // The image carries BOTH view tables — the exporter folds both — but is told about one
        // product only, which is how an omission in that list looks from the reading side.
        let based = source.based_image(90, &[], tally_base()).unwrap();
        assert!(based.views.iter().any(|t| t.name == "ledger"));

        let (mut fresh, _) = empty_tally_store(2);
        fresh.connection().execute_batch(ledger_table).unwrap();
        fresh.register_reducer(Box::new(Ledger));
        let err = fresh.load_image(&based).unwrap_err();
        assert!(
            matches!(&err, crate::image::ImageError::MissingViewBase { domain } if domain == "ledger"),
            "{err}"
        );
        assert!(tally_rows(&fresh).is_empty(), "a refusal writes nothing");
    }

    /// The residue folds once a build understands its shape (spec §4.5 step 6) — additively, over
    /// views that were taken rather than rebuilt.
    #[test]
    fn a_based_import_folds_a_residue_op_this_build_understands() {
        struct Wider;
        impl Reducer for Wider {
            fn domain(&self) -> &'static str {
                "tally"
            }
            fn is_foldable(&self, _: &Op) -> bool {
                true
            }
            fn changes(&self, op: &Op) -> Vec<crate::change::Change> {
                vec![tally_change(op)]
            }
            fn view_tables(&self) -> &'static [&'static str] {
                &["tally"]
            }
        }
        let (mut s, _) = tally_store(1);
        let mut unknown = tally_op("odd", "t.9", "z", 5, 2);
        unknown.target_kind = "something-else".into();
        s.apply(&[tally_op("a", "t.1", "x", 3, 2), unknown]);
        let based = s.based_image(90, &[], tally_base()).unwrap();
        assert_eq!(based.base.as_ref().unwrap().residue, 1);

        let mut fresh = Store::open_in_memory(2);
        fresh
            .connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        fresh.register_reducer(Box::new(Wider));
        fresh.load_image(&based).unwrap();
        let mut rows = tally_rows(&fresh);
        rows.sort();
        assert_eq!(
            rows,
            vec![
                ("t.1".to_string(), "x".to_string(), 3, 2),
                ("t.9".to_string(), "z".to_string(), 5, 2),
            ],
            "the taken row stands, and the residue folded beside it"
        );
    }

    /// A based database carries its own compatibility floor, so a binary that cannot read
    /// `log_base` — and would therefore mint against a clock of zero — refuses the file.
    #[test]
    fn a_based_import_raises_that_files_own_compatibility_floor() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("db.sqlite");
        let path = path.to_str().unwrap();
        let (mut source, _) = tally_store(1);
        source.apply(&[tally_op("a", "t.1", "x", 3, 2)]);
        let based = source.based_image(90, &[], tally_base()).unwrap();
        assert_eq!(
            based.min_compatible,
            schema::BASED_MIN_COMPATIBLE,
            "and the image says so too, for a reader that checks before loading"
        );

        let mut fresh = Store::open(path, 2).unwrap();
        assert_eq!(
            schema::db_min_compatible(fresh.connection()).unwrap(),
            schema::MIN_COMPATIBLE_SCHEMA_VERSION,
            "an ordinary workspace keeps the baseline floor"
        );
        fresh
            .connection()
            .execute_batch(
                "CREATE TABLE tally(id TEXT PRIMARY KEY, v TEXT, v_l INTEGER, v_s INTEGER)",
            )
            .unwrap();
        fresh.register_reducer(Box::new(TallyReducer {
            folds: Arc::new(AtomicUsize::new(0)),
        }));
        fresh.load_image(&based).unwrap();
        assert_eq!(
            schema::db_min_compatible(fresh.connection()).unwrap(),
            schema::BASED_MIN_COMPATIBLE
        );
    }
}

//! What the tests of a whole run share: a git repository with its space and a v1 workspace in
//! `.nxs/`, a small v1 log, and the run's input.

#![allow(dead_code)]

use std::path::{Path, PathBuf};
use std::process::Command;

use nexus_flow_core::model::{EdgeKind, Op as CoreOp};
use nexus_flow_core::store::Store;
use nexus_flow_migrate::run::{self, Input, MigrateError, Migrated};
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};
use nexus_memory::store::MemoryStore;

use crate::fixture::{self, Fixture};
use crate::replay_run::block_on;

/// The workspace's identity: its stream id, as the fixture binds it.
pub const WORKSPACE: &str = "nxsflow-nexus-flow";

/// A git repository on `main` with its space, holding a v1 workspace in `.nxs/`, and the device's
/// data directory.
pub struct Repo {
    pub v1: Fixture,
    pub data: DataDir,
    _data_dir: PathBuf,
}

impl Repo {
    pub fn new(test: &str, ops: &[CoreOp]) -> Repo {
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

    pub fn keys(&self) -> DeviceKeys {
        DeviceKeys::File(self.data.root().join("device.keys"))
    }

    pub fn input(&self) -> Input {
        Input {
            repo: self.v1.root().to_path_buf(),
            data: self.data.clone(),
            keys: self.keys(),
            workspace: self.v1.nxs(),
            now: "2026-12-08T10:00:00Z".to_owned(),
            by: "nxs test".to_owned(),
        }
    }

    pub fn device(&self) -> Opened {
        block_on(opened::repository(self.v1.root(), &self.data, self.keys())).unwrap()
    }

    pub fn migrate(&self) -> Result<Migrated, MigrateError> {
        block_on(run::migrate(&self.input()))
    }
}

pub fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// Writes `ops` into the fixture's log, as v1 stores them.
pub fn insert(v1: &Fixture, ops: &[CoreOp]) {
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
pub fn log() -> Vec<CoreOp> {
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

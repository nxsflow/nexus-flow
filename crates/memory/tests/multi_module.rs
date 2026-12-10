//! P2 acceptance (nexus-flow-aye.23): the first real test of the "multiple products, ONE DB"
//! thesis (spec §6/§7). nxm and nxf share ONE `.nxs/` op-log; fact and task ops coexist; each
//! reducer folds only its domain (foreign domain: store-don't-fold, no cross-contamination).
//!
//! These are the only tests in this crate that reference flow — as DEV-deps. The memory LIBRARY
//! stays flow-free (spec §4.4); only this cross-product proof references both products.

use nexus_flow_core::store::Store as FlowStore;
use nexus_memory::store::{MemoryQuery, MemoryStore};

fn tmp_db() -> String {
    std::env::temp_dir()
        .join(format!("nxs-p2-{}.db", ulid::Ulid::new()))
        .to_str()
        .unwrap()
        .to_string()
}

#[test]
fn fact_and_task_coexist_in_one_op_log_without_cross_contamination() {
    let path = tmp_db();

    // Process 1 — flow writes a task into the shared workspace db.
    {
        let mut flow = FlowStore::open(&path, 1).unwrap();
        flow.create_item("t.1", "task", "Write the CLI", "alice");
    }
    // Process 2 — memory writes a fact into the SAME db (a separate `nxm` invocation; it recovers
    // the Lamport clock past flow's ops on open, so the two products never collide).
    {
        let mut mem = MemoryStore::open(&path, 1).unwrap();
        mem.set_wall_clock("2026-06-20T10:00:00Z");
        mem.remember("auth-jwt", "auth uses JWT", "alice");
    }

    // Both domains live in ONE op-log.
    {
        let flow = FlowStore::open(&path, 1).unwrap();
        assert_eq!(
            flow.op_count(),
            4,
            "task (type+title+status = 3) + fact (1) coexist in one log"
        );
        // flow's view holds its task — and the fact's key never leaks into flow's items
        // (flow's task reducer store-don't-folds the fact domain).
        assert!(flow.get_item("t.1").unwrap().is_some(), "the task survives");
        assert!(
            flow.get_item("auth-jwt").unwrap().is_none(),
            "no fact key contaminates flow's items"
        );
    }
    // memory's view holds its fact — and the task id never leaks into memories.
    {
        let mem = MemoryStore::open(&path, 1).unwrap();
        assert_eq!(
            mem.recall("auth-jwt").unwrap().unwrap().body.as_deref(),
            Some("auth uses JWT")
        );
        assert!(
            mem.get("t.1").unwrap().is_none(),
            "no task id contaminates the memories view"
        );
        assert_eq!(
            mem.memories(&MemoryQuery::default()).unwrap().len(),
            1,
            "exactly the one fact — no task cross-contamination"
        );
    }

    std::fs::remove_file(&path).ok();
}

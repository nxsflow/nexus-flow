//! NXS-379: what the catch-up of late ops (RFC 0008, "Several devices") folds its base from, and
//! the links between items that only late ops hold. The base is the fold of every op the space's
//! records hold, ops this replica never received included, so a field one of them set is no false
//! late conflict. A link from an item a late op creates to an item whose ticket the same catch-up
//! creates later lands once that ticket exists. A link or parent to an item v1 has no row for,
//! which the space cannot hold, is no late conflict when a late op changes it (NXS-418).

mod fixture;
mod moved_repo;
mod replay_run;

use moved_repo::{insert, log, Repo};
use nexus_flow_core::model::{EdgeKind, Op as CoreOp};
use nexus_flow_core::store::Store;
use nexus_flow_migrate::marker;
use nexus_flow_migrate::run::{Mismatch, State};
use nexus_flow_store::migration::replay::{self, Field, MovedTicket};
use replay_run::block_on;
use std::collections::BTreeMap;

/// The flow ops the replica of `site` writes after it has seen `seen`, in its own order: its
/// ops that are not among `seen`.
fn written_by(site: i64, seen: &[CoreOp], write: impl FnOnce(&mut Store)) -> Vec<CoreOp> {
    let mut store = Store::open_in_memory(site);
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
        .filter(|op| op.site == site && !seen.iter().any(|s| s.op_id == op.op_id))
        .collect()
}

/// Every ticket of the run `run`, by v1 id.
fn tickets(repo: &Repo, run: &str) -> BTreeMap<String, MovedTicket> {
    let device = repo.device();
    let resumed = block_on(replay::resume(&device, run)).unwrap();
    block_on(replay::moved(&device, &resumed.tickets)).unwrap()
}

/// Lets the replica in `repo` catch up `late` after the first run, and returns its run.
fn catch_up(repo: &Repo, late: &[CoreOp]) -> nexus_flow_migrate::run::Migrated {
    insert(&repo.v1, late);
    marker::undo(&repo.v1.nxs()).unwrap();
    let caught = repo.migrate().unwrap();
    assert_eq!(caught.state, State::CaughtUp);
    caught
}

#[test]
fn an_op_only_the_space_holds_is_in_the_base_and_raises_no_false_late_conflict() {
    // The first device's replica holds an op of site 2 that sets a title; the second device's
    // replica never received it.
    let base = log();
    let unseen = written_by(2, &base, |s| {
        s.set_field("6j6v.bbbb", "title", Some("Dark theme".to_owned()), "di");
    });
    let first_log: Vec<CoreOp> = base.iter().chain(&unseen).cloned().collect();
    let repo = Repo::new("catch-up-base", &first_log);
    let first = repo.migrate().unwrap();
    assert_eq!(
        tickets(&repo, &first.run)["6j6v.bbbb"].fields["title"],
        Field::Text("Dark theme".to_owned())
    );
    for op in &unseen {
        repo.v1
            .sql(&format!("DELETE FROM ops WHERE op_id = '{}'", op.op_id));
    }
    // The second device sets the title after the op it never received, in v1's order.
    let late = written_by(3, &base, |s| {
        s.set_field("6j6v.bbbb", "title", Some("Late title".to_owned()), "cy");
    });
    assert!(
        (late[0].lamport, late[0].site) > (unseen[0].lamport, unseen[0].site),
        "the late op comes after the unseen one in v1's order"
    );

    let caught = catch_up(&repo, &late);
    assert_eq!(
        caught.late_conflicts,
        Vec::<Mismatch>::new(),
        "the space holds the value the move wrote, so the late op lands"
    );
    assert_eq!(
        tickets(&repo, &first.run)["6j6v.bbbb"].fields["title"],
        Field::Text("Late title".to_owned())
    );
}

#[test]
fn a_link_to_an_item_created_later_in_the_same_catch_up_lands() {
    let base = log();
    let repo = Repo::new("catch-up-links", &base);
    let first = repo.migrate().unwrap();
    let late = written_by(3, &base, |s| {
        s.create_item("k2p9.cccc", "chore", "First late item", "cy");
        s.create_item("k2p9.dddd", "chore", "Second late item", "cy");
        s.add_edge("k2p9.cccc", "k2p9.dddd", EdgeKind::Dep, "cy");
    });

    catch_up(&repo, &late);
    let moved = tickets(&repo, &first.run);
    assert!(
        moved["k2p9.cccc"].depends_on.contains("k2p9.dddd"),
        "{:?}",
        moved["k2p9.cccc"]
    );
}

#[test]
fn a_moved_items_link_to_an_item_a_later_late_op_creates_lands() {
    let base = log();
    let repo = Repo::new("catch-up-moved-link", &base);
    let first = repo.migrate().unwrap();
    // Site 3 links a moved item to an item site 4 creates after it, in v1's order.
    let linking = written_by(3, &base, |s| {
        s.add_edge("6j6v.aaaa", "k2p9.eeee", EdgeKind::Dep, "cy");
    });
    let seen: Vec<CoreOp> = base.iter().chain(&linking).cloned().collect();
    let creating = written_by(4, &seen, |s| {
        s.create_item("k2p9.eeee", "chore", "Late target", "di");
    });
    let late: Vec<CoreOp> = linking.iter().chain(&creating).cloned().collect();

    catch_up(&repo, &late);
    let moved = tickets(&repo, &first.run);
    assert!(moved.contains_key("k2p9.eeee"));
    assert!(
        moved["6j6v.aaaa"].depends_on.contains("k2p9.eeee"),
        "{:?}",
        moved["6j6v.aaaa"]
    );
}

/// The small log, with links from moved items to `zzzz.none`, an item v1 holds no row for: a
/// dependency of `6j6v.aaaa` and the parent of `6j6v.bbbb`.
fn log_with_unheld_links() -> Vec<CoreOp> {
    let base = log();
    let unheld = written_by(1, &base, |s| {
        s.add_edge("6j6v.aaaa", "zzzz.none", EdgeKind::Dep, "ana");
        s.add_edge("6j6v.bbbb", "zzzz.none", EdgeKind::Parent, "ana");
    });
    base.into_iter().chain(unheld).collect()
}

#[test]
fn a_late_removal_of_a_link_to_an_item_without_a_row_is_no_late_conflict() {
    let base = log_with_unheld_links();
    let repo = Repo::new("catch-up-unheld-link", &base);
    let first = repo.migrate().unwrap();
    assert!(tickets(&repo, &first.run)["6j6v.aaaa"]
        .depends_on
        .is_empty());
    let late = written_by(3, &base, |s| {
        s.remove_edge("6j6v.aaaa", "zzzz.none", EdgeKind::Dep, "cy");
    });

    let caught = catch_up(&repo, &late);
    assert_eq!(caught.late_conflicts, Vec::<Mismatch>::new());
    assert!(tickets(&repo, &first.run)["6j6v.aaaa"]
        .depends_on
        .is_empty());
}

#[test]
fn a_late_parent_replacing_a_parent_without_a_row_lands_without_a_late_conflict() {
    let base = log_with_unheld_links();
    let repo = Repo::new("catch-up-unheld-parent", &base);
    let first = repo.migrate().unwrap();
    assert_eq!(tickets(&repo, &first.run)["6j6v.bbbb"].parent, None);
    let late = written_by(3, &base, |s| {
        s.set_parent("6j6v.bbbb", "6j6v.aaaa", "cy").unwrap();
    });

    let caught = catch_up(&repo, &late);
    assert_eq!(caught.late_conflicts, Vec::<Mismatch>::new());
    assert_eq!(
        tickets(&repo, &first.run)["6j6v.bbbb"].parent.as_deref(),
        Some("6j6v.aaaa")
    );
}

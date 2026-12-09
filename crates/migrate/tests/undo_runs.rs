//! NXS-380: two runs in one space, the second through `--from`, whose migration member takes the
//! tag the first run's member freed (RFC 0008, "The migration member", "Workspaces outside a
//! repository"). The undo of one run supersedes only the decisions that run wrote, and each run's
//! report counts only the memories it moved.

mod fixture;
mod moved_repo;
mod replay_run;

use fixture::Fixture;
use moved_repo::{insert, log, Repo};
use nexus_flow_core::model::Op as CoreOp;
use nexus_flow_core::store::Store;
use nexus_flow_migrate::command::{self, Command};
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::MigrationReport;
use nexus_flow_store::decisions::{self, DecisionFilter};
use nexus_flow_store::testing;
use nexus_memory::store::MemoryStore;
use replay_run::block_on;

/// The command for `repo`'s own workspace, with surroundings that hold nothing.
fn command(repo: &Repo) -> Command {
    let input = repo.input();
    Command {
        dir: input.repo,
        data: input.data,
        keys: input.keys,
        from: None,
        now: input.now,
        by: input.by,
        around: Surroundings::default(),
    }
}

/// A second workspace's log: one item and one memory, none of them the first log's.
fn other_log() -> Vec<CoreOp> {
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

/// A workspace outside the repository, holding `other_log`.
fn other_workspace() -> Fixture {
    let other = Fixture::v1();
    other.write(
        "replica.toml",
        "site_id = 1\nprefix = \"k2p9\"\nreplica_uuid = \"other-replica\"\n",
    );
    other.remove("sync.toml");
    insert(&other, &other_log());
    other
}

/// Moves the repository's own workspace, then `other` with `--from`, and checks that the second
/// run's member took the first's tag. A new migration member picks a free tag at random, so every
/// other tag is held first, as a space whose tags are almost all taken leaves it.
fn two_runs(repo: &Repo, other: &Fixture) -> (MigrationReport, MigrationReport) {
    let first = block_on(command::migrate(&command(repo))).unwrap();
    block_on(testing::hold_every_tag_but(
        repo.v1.root(),
        &repo.data,
        repo.keys(),
        first.tag.as_deref(),
    ));
    let second = block_on(command::migrate(&Command {
        from: Some(other.nxs()),
        ..command(repo)
    }))
    .unwrap();
    assert_ne!(first.member, second.member);
    assert!(first.tag.is_some());
    assert_eq!(first.tag, second.tag, "the second run reuses the freed tag");
    (first, second)
}

/// The ids of the decisions in force that `member` wrote.
fn current_by(repo: &Repo, member: &str) -> Vec<String> {
    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    block_on(decisions::list_full(&repo.device(), &current))
        .unwrap()
        .into_iter()
        .filter(|d| d.author == member)
        .map(|d| d.id)
        .collect()
}

#[test]
fn undo_leaves_the_decisions_of_a_later_run_with_the_same_tag_in_force() {
    let repo = Repo::new("undo-runs-tag", &log());
    let other = other_workspace();
    let (first, second) = two_runs(&repo, &other);
    let theirs = current_by(&repo, second.member.as_deref().unwrap());
    assert_eq!(theirs.len(), 1, "the second run's memory");

    block_on(command::undo(&command(&repo), Some("ana"))).unwrap();

    assert!(current_by(&repo, first.member.as_deref().unwrap()).is_empty());
    assert_eq!(
        current_by(&repo, second.member.as_deref().unwrap()),
        theirs,
        "the second run's decision stays in force"
    );
}

#[test]
fn a_runs_report_counts_only_the_memories_it_moved() {
    let repo = Repo::new("undo-runs-count", &log());
    let other = other_workspace();

    let (first, second) = two_runs(&repo, &other);

    assert_eq!(first.counts.memories, 2);
    assert_eq!(second.counts.memories, 1);
}

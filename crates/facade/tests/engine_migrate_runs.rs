//! NXS-380: two runs in one space through the seam, the second with `from`, whose migration member
//! takes the tag the first run's member freed (RFC 0008, "The migration member", "Workspaces
//! outside a repository"). Undoing the first run supersedes only the decisions it wrote, and each
//! run's report counts only the memories it moved.

mod common;

use std::path::{Path, PathBuf};
use std::process::Command;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, MigrateOptions, MigrationReport, Options};
use nexus_flow_migrate::testing::{other_v1_workspace, v1_workspace};
use nexus_flow_store::decisions::{self, DecisionFilter};
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::testing;

fn git(dir: &Path, args: &[&str]) {
    let status = Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

/// A repository with its space and a v1 workspace in `.nxs/`, a second v1 workspace outside it,
/// and the engine's options.
fn repository(test: &str) -> (PathBuf, PathBuf, Options) {
    let base = scratch(test);
    let repo = base.join("repo");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "Start"]);
    let options = options(&base.join("data"));
    block_on(init(&repo, &options.data, options.keys.clone())).unwrap();
    v1_workspace(&repo);
    let other = other_v1_workspace(&base.join("other"));
    (repo, other, options)
}

fn engine(repo: &Path, options: &Options) -> Engine {
    block_on(Engine::open_with(repo, options.clone())).unwrap()
}

/// Moves the repository's own workspace, then `other` with `from`, and checks that the second
/// run's member took the first's tag. A new migration member picks a free tag at random, so every
/// other tag is held first, as a space whose tags are almost all taken leaves it.
fn two_runs(repo: &Path, other: &Path, options: &Options) -> (MigrationReport, MigrationReport) {
    let first = block_on(engine(repo, options).migrate(MigrateOptions::default())).unwrap();
    block_on(testing::hold_every_tag_but(
        repo,
        &options.data,
        options.keys.clone(),
        first.tag.as_deref(),
    ));
    let second = block_on(engine(repo, options).migrate(MigrateOptions {
        from: Some(other.to_path_buf()),
    }))
    .unwrap();
    assert_ne!(first.member, second.member);
    assert!(first.tag.is_some());
    assert_eq!(first.tag, second.tag, "the second run reuses the freed tag");
    (first, second)
}

/// The ids of the decisions in force that `member` wrote.
fn current_by(repo: &Path, options: &Options, member: &str) -> Vec<String> {
    let device = block_on(opened::repository(
        repo,
        &options.data,
        options.keys.clone(),
    ))
    .unwrap();
    let current = DecisionFilter {
        current: true,
        ..DecisionFilter::default()
    };
    block_on(decisions::list_full(&device, &current))
        .unwrap()
        .into_iter()
        .filter(|d| d.author == member)
        .map(|d| d.id)
        .collect()
}

#[test]
fn undo_leaves_the_decisions_of_a_later_run_with_the_same_tag_in_force() {
    let (repo, other, options) = repository("engine-migrate-runs-undo");
    let (first, second) = two_runs(&repo, &other, &options);
    let theirs = current_by(&repo, &options, second.member.as_deref().unwrap());
    assert_eq!(theirs.len(), 1, "the second run's memory");

    block_on(engine(&repo, &options).migrate_undo(MigrateOptions::default())).unwrap();

    assert!(current_by(&repo, &options, first.member.as_deref().unwrap()).is_empty());
    assert_eq!(
        current_by(&repo, &options, second.member.as_deref().unwrap()),
        theirs,
        "the second run's decisions stay in force"
    );
}

#[test]
fn a_runs_report_counts_only_the_memories_it_moved() {
    let (repo, other, options) = repository("engine-migrate-runs-count");

    let (first, second) = two_runs(&repo, &other, &options);

    assert_eq!(first.counts.memories, 1);
    assert_eq!(second.counts.memories, 1);
}

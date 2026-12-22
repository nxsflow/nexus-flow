//! The merge of a second copy of the project into the account's existing space, on the seam (RFC
//! 0012, "When a second copy of the project merges"; NXS-554). A device ran `nxs init` in its own
//! account before it was in the person's, and made tickets there; the person's account already
//! holds a space of the same origin:
//!
//! - `Engine::device_may_merge_with` says, before the device pairs, whether its copy may merge.
//! - Once it paired beside its own account, `Engine::device_catch_up` syncs until the account's
//!   spaces are in the new database and writes the device's records there.
//! - `Engine::device_merge_candidates_with` lists the spaces it may merge into,
//!   `Engine::device_merge_plan_with` counts what moves, and `Engine::device_merge_with` copies it
//!   and names the space in `nexus-flow.toml`; a merge that stopped is found by
//!   `Engine::device_merge_unfinished_with` and carried on by `Engine::device_merge_with`.
//! - A fresh copy is not copied: `Engine::device_use_space_with` names the account's space.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, set_relay, Engine, NewNote, NewTicket, Options, TicketQuery};
use nexus_flow_store::space_merge::{self, MergeError};
use nexus_flow_store::testing::relay::Relay;

const WAIT: Duration = Duration::from_secs(30);

/// Runs git in `dir`, with no machine configuration; fails the test when git fails.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A checkout at `dir` whose remote `origin` is `url`; none when `url` is `None`.
fn checkout(dir: &Path, url: Option<&str>) {
    fs::create_dir_all(dir).unwrap();
    git(dir, &["init", "-q"]);
    if let Some(url) = url {
        git(dir, &["remote", "add", "origin", url]);
    }
}

fn ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "chore".to_owned(),
        title: title.to_owned(),
        description: "Written on this machine".to_owned(),
        ..NewTicket::default()
    }
}

/// The space `nexus-flow.toml` at `repo` names.
fn named(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    text.lines()
        .find_map(|l| l.strip_prefix("repository = \""))
        .and_then(|l| l.strip_suffix('"'))
        .expect("nexus-flow.toml names a repository space")
        .to_owned()
}

/// The titles of every unarchived ticket of the space `engine` is open on, sorted.
fn titles(engine: &Engine) -> Vec<String> {
    let page = block_on(engine.tickets(TicketQuery::default())).unwrap();
    let mut titles: Vec<String> = page.items.into_iter().map(|t| t.title).collect();
    titles.sort();
    titles
}

/// The first computer, whose account holds the project's space with one ticket, synced through
/// `relay`; and the second computer, whose own account holds a copy of the same project that
/// `write` fills, not yet paired.
struct Two {
    base: PathBuf,
    first_repo: PathBuf,
    second_repo: PathBuf,
    first: Options,
    second: Options,
    relay: Relay,
    /// The account's space, the first computer's.
    into: String,
    /// The copy's space, the second computer's.
    old: String,
}

fn two(test: &str, second_origin: Option<&str>, write: impl FnOnce(&Engine)) -> Two {
    let base = scratch(test);
    let first_repo = base.join("first");
    let second_repo = base.join("second");
    checkout(&first_repo, Some("git@github.com:nxsflow/nexus-flow.git"));
    checkout(&second_repo, second_origin);
    let first = options(&base.join("first-data"));
    let second = options(&base.join("second-data"));
    block_on(Engine::device_account_create_with(first.clone())).unwrap();
    let into = block_on(init_with(&first_repo, first.clone()))
        .unwrap()
        .space;
    let relay = block_on(Relay::allowing(&first.data, first.keys.clone()));
    for setup in [&first, &second] {
        set_relay(setup, &relay.url().parse().unwrap()).unwrap();
    }
    let mut engine = block_on(Engine::open_with(&first_repo, first.clone())).unwrap();
    block_on(engine.ticket_create(ticket("From the first computer"))).unwrap();
    block_on(engine.sync(Some(WAIT))).unwrap();
    drop(engine);

    block_on(Engine::device_account_create_with(second.clone())).unwrap();
    let old = block_on(init_with(&second_repo, second.clone()))
        .unwrap()
        .space;
    let engine = block_on(Engine::open_with(&second_repo, second.clone())).unwrap();
    write(&engine);
    drop(engine);
    Two {
        base,
        first_repo,
        second_repo,
        first,
        second,
        relay,
        into,
        old,
    }
}

impl Two {
    /// Pairs the second computer into the first one's account beside its own, as the setup does,
    /// and brings the account's spaces in.
    fn pair(&self) {
        let requested = block_on(Engine::device_join_leave_account_with(
            &self.second_repo,
            self.second.clone(),
        ))
        .unwrap();
        let mut first = block_on(Engine::open_with(&self.first_repo, self.first.clone())).unwrap();
        let paired = block_on(first.device_pair(&requested.invitation)).unwrap();
        block_on(first.sync(Some(WAIT))).unwrap();
        drop(first);
        block_on(Engine::device_join_complete_with(
            &self.second_repo,
            self.second.clone(),
            &paired.answer,
        ))
        .unwrap();
        let mut second =
            block_on(Engine::open_with(&self.second_repo, self.second.clone())).unwrap();
        block_on(second.device_catch_up(Some(WAIT))).unwrap();
    }

    fn second_engine(&self) -> Engine {
        block_on(Engine::open_with(&self.second_repo, self.second.clone())).unwrap()
    }
}

impl Drop for Two {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
        let _ = &self.relay;
    }
}

/// The copy's tickets: one that a second depends on, and a note on the second.
fn tickets_and_a_note(engine: &Engine) {
    let first = block_on(engine.ticket_create(ticket("Copied first"))).unwrap();
    let second = block_on(engine.ticket_create(NewTicket {
        depends_on: vec![first.key.clone()],
        ..ticket("Copied second")
    }))
    .unwrap();
    block_on(engine.ticket_note(NewNote {
        ticket: second.key,
        body: "A note of the copy".to_owned(),
        reply_to: None,
    }))
    .unwrap();
}

#[test]
fn a_device_without_a_database_has_no_copy_to_merge() {
    let base = scratch("space-merge-none");
    let may = block_on(Engine::device_may_merge_with(
        &base.join("repo"),
        options(&base.join("data")),
    ))
    .unwrap();
    assert_eq!(may, None);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_copy_without_an_origin_may_not_merge() {
    let base = scratch("space-merge-no-origin");
    let repo = base.join("repo");
    checkout(&repo, None);
    let setup = options(&base.join("data"));
    block_on(Engine::device_account_create_with(setup.clone())).unwrap();
    block_on(init_with(&repo, setup.clone())).unwrap();

    let may = block_on(Engine::device_may_merge_with(&repo, setup)).unwrap();

    assert_eq!(may, None);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_copy_with_tickets_merges_into_the_account_s_space_with_its_links() {
    let two = two(
        "space-merge-links",
        Some("https://GitHub.com/NxsFlow/Nexus-Flow"),
        tickets_and_a_note,
    );
    let may = block_on(Engine::device_may_merge_with(
        &two.second_repo,
        two.second.clone(),
    ))
    .unwrap()
    .expect("the copy may merge");
    assert_eq!(may.key(), "github.com/nxsflow/nexus-flow");
    two.pair();

    let candidates = block_on(Engine::device_merge_candidates_with(
        &two.second_repo,
        two.second.clone(),
    ))
    .unwrap();
    assert_eq!(candidates.len(), 1, "{candidates:?}");
    assert_eq!(candidates[0].space, two.into);
    assert_eq!(candidates[0].tickets, 1);
    let plan = block_on(Engine::device_merge_plan_with(
        &two.second_repo,
        two.second.clone(),
        &two.into,
    ))
    .unwrap();
    assert_eq!(
        (plan.old.as_str(), plan.into.as_str()),
        (two.old.as_str(), two.into.as_str())
    );
    assert_eq!((plan.tickets, plan.notes, plan.decisions), (2, 1, 0));
    assert_eq!(named(&two.second_repo), two.old, "planning wrote nothing");

    let merged = block_on(Engine::device_merge_with(
        &two.second_repo,
        two.second.clone(),
        &two.into,
    ))
    .unwrap();

    assert_eq!(merged.plan, plan);
    assert_eq!(named(&two.second_repo), two.into);
    assert!(
        two.second.data.root().join("device").is_dir(),
        "the old database is kept"
    );
    let engine = two.second_engine();
    assert_eq!(
        titles(&engine),
        ["Copied first", "Copied second", "From the first computer"]
    );
    let page = block_on(engine.tickets(TicketQuery::default())).unwrap();
    let key_of = |title: &str| {
        page.items
            .iter()
            .find(|t| t.title == title)
            .map(|t| t.key.clone())
            .unwrap()
    };
    let second = block_on(engine.ticket(&key_of("Copied second"))).unwrap();
    let deps: Vec<&str> = second.deps.iter().map(|d| d.key.as_str()).collect();
    assert_eq!(deps, [key_of("Copied first").as_str()], "the link survived");
    assert_eq!(second.notes.len(), 1, "{:?}", second.notes);
    assert_eq!(second.notes[0].body, "A note of the copy");
    let members: Vec<String> = block_on(engine.members())
        .unwrap()
        .into_iter()
        .map(|m| m.member)
        .collect();
    let author = second.notes[0]
        .created_by
        .clone()
        .expect("the note has an author");
    assert!(
        members.contains(&author),
        "the author is the device's member in the account's space: {author} among {members:?}"
    );
    assert_eq!(
        block_on(Engine::device_merge_unfinished_with(
            &two.second_repo,
            two.second.clone()
        ))
        .unwrap(),
        None
    );
}

#[test]
fn a_merge_that_stopped_is_carried_on_and_copies_nothing_twice() {
    let two = two(
        "space-merge-stopped",
        Some("git@github.com:nxsflow/nexus-flow.git"),
        tickets_and_a_note,
    );
    two.pair();

    let stopped = block_on(space_merge::run_with(
        &two.second_repo,
        &two.second.data,
        two.second.keys.clone(),
        &two.into,
        Some(2),
    ));

    assert!(matches!(stopped, Err(MergeError::Stopped)), "{stopped:?}");
    assert_eq!(
        named(&two.second_repo),
        two.old,
        "a merge that stopped names the copy"
    );
    assert_eq!(
        block_on(Engine::device_merge_unfinished_with(
            &two.second_repo,
            two.second.clone()
        ))
        .unwrap()
        .as_deref(),
        Some(two.into.as_str())
    );
    let merged = block_on(Engine::device_merge_with(
        &two.second_repo,
        two.second.clone(),
        &two.into,
    ))
    .unwrap();
    assert_eq!(merged.plan.tickets, 2);
    assert_eq!(named(&two.second_repo), two.into);
    let engine = two.second_engine();
    assert_eq!(
        titles(&engine),
        ["Copied first", "Copied second", "From the first computer"],
        "every ticket once"
    );
}

#[test]
fn the_merge_reaches_the_account_s_other_device_only_once_the_device_syncs() {
    let two = two(
        "space-merge-sync",
        Some("git@github.com:nxsflow/nexus-flow.git"),
        tickets_and_a_note,
    );
    two.pair();
    block_on(Engine::device_merge_with(
        &two.second_repo,
        two.second.clone(),
        &two.into,
    ))
    .unwrap();
    let mut first = block_on(Engine::open_with(&two.first_repo, two.first.clone())).unwrap();
    block_on(first.sync(Some(WAIT))).unwrap();
    assert_eq!(
        titles(&first),
        ["From the first computer"],
        "the merge synced on its own"
    );
    drop(first);

    let mut second = two.second_engine();
    block_on(second.sync(Some(WAIT))).unwrap();
    drop(second);

    let mut first = block_on(Engine::open_with(&two.first_repo, two.first.clone())).unwrap();
    block_on(first.sync(Some(WAIT))).unwrap();
    assert_eq!(
        titles(&first),
        ["Copied first", "Copied second", "From the first computer"]
    );
}

#[test]
fn a_space_of_another_origin_is_no_candidate() {
    let two = two(
        "space-merge-other",
        Some("git@github.com:nxsflow/another-project.git"),
        tickets_and_a_note,
    );
    two.pair();

    let candidates = block_on(Engine::device_merge_candidates_with(
        &two.second_repo,
        two.second.clone(),
    ))
    .unwrap();
    assert!(candidates.is_empty(), "{candidates:?}");
    let refused = block_on(Engine::device_merge_with(
        &two.second_repo,
        two.second.clone(),
        &two.into,
    ));
    assert!(refused.is_err(), "{refused:?}");
    assert_eq!(named(&two.second_repo), two.old);
}

#[test]
fn a_fresh_copy_uses_the_account_s_space_instead_of_a_second_one() {
    let two = two(
        "space-merge-fresh",
        Some("git@github.com:nxsflow/nexus-flow.git"),
        |_| {},
    );
    two.pair();
    let candidates = block_on(Engine::device_merge_candidates_with(
        &two.second_repo,
        two.second.clone(),
    ))
    .unwrap();
    assert_eq!(candidates.len(), 1, "{candidates:?}");

    block_on(Engine::device_use_space_with(
        &two.second_repo,
        two.second.clone(),
        &candidates[0].space,
    ))
    .unwrap();

    assert_eq!(named(&two.second_repo), two.into);
    let engine = two.second_engine();
    assert_eq!(titles(&engine), ["From the first computer"]);
}

#[test]
fn a_merge_stopped_after_any_of_its_changes_is_carried_on_and_copies_nothing_twice() {
    let mut stop = 0;
    loop {
        let two = two(
            &format!("space-merge-stop-{stop}"),
            Some("git@github.com:nxsflow/nexus-flow.git"),
            tickets_and_a_note,
        );
        two.pair();
        let run = block_on(space_merge::run_with(
            &two.second_repo,
            &two.second.data,
            two.second.keys.clone(),
            &two.into,
            Some(stop),
        ));
        match run {
            Err(MergeError::Stopped) => {}
            Ok(_) => {
                // The start, three copies, the linking state and a link at least came before.
                assert!(stop >= 5, "the merge completed after {stop} changes");
                break;
            }
            Err(e) => panic!("the merge failed after {stop} changes: {e}"),
        }
        assert_eq!(named(&two.second_repo), two.old, "stopped after {stop}");
        block_on(Engine::device_merge_with(
            &two.second_repo,
            two.second.clone(),
            &two.into,
        ))
        .unwrap();
        let engine = two.second_engine();
        assert_eq!(
            titles(&engine),
            ["Copied first", "Copied second", "From the first computer"],
            "every ticket once after a stop after {stop} changes"
        );
        let page = block_on(engine.tickets(TicketQuery::default())).unwrap();
        let second = page
            .items
            .iter()
            .find(|t| t.title == "Copied second")
            .unwrap();
        let second = block_on(engine.ticket(&second.key)).unwrap();
        assert_eq!(second.deps.len(), 1, "the link after a stop after {stop}");
        assert_eq!(second.notes.len(), 1, "one note after a stop after {stop}");
        stop += 1;
    }
}

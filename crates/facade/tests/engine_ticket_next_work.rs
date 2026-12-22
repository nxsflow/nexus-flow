//! `Engine::ticket_next` does work in proportion to the board, not to the board's dependency
//! depth or its work links (NXS-595): on a board whose tickets each depend on the one before and
//! carry a merged PR, doubling the tickets at most doubles the store's reads, and "on main" runs
//! the same few `git` commands however many work links there are. The counts come from the store's
//! test counter, so the bound holds on any machine, however slow.

mod common;

use std::path::Path;
use std::process::Command;

use common::{block_on, options, scratch};
use nexus_flow_facade::{Engine, NewTicket, NewWork, TicketClose, TicketQuery, TicketUpdate};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::work::{self, Work};

/// Runs git in `repo` and returns its output, trimmed.
fn git(repo: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .arg("-C")
        .arg(repo)
        .args(args)
        .output()
        .unwrap();
    assert!(out.status.success(), "git {args:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// The work `ticket next` does on a board of `count` tickets in a chain, each depending on the
/// one before; all but the last two are closed as done with a PR merged into `main`.
fn next_on_a_chain(test: &str, count: usize) -> Work {
    let base = scratch(test);
    let repo = base.join("repo");
    git(&repo, &["init", "-q", "-b", "main"]);
    git(&repo, &["config", "user.email", "test@example.com"]);
    git(&repo, &["config", "user.name", "test"]);
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    git(&repo, &["commit", "-q", "--allow-empty", "-m", "start"]);
    let engine = block_on(Engine::open_with(&repo, setup)).unwrap();
    let mut before: Option<String> = None;
    for at in 0..count {
        let ticket = block_on(engine.ticket_create(NewTicket {
            kind: "feature".to_owned(),
            title: format!("Ticket {at}"),
            description: "Why it exists".to_owned(),
            ..NewTicket::default()
        }))
        .unwrap();
        if let Some(dep) = before.replace(ticket.key.clone()) {
            let update = TicketUpdate {
                add_dep: vec![dep],
                ..TicketUpdate::default()
            };
            block_on(engine.ticket_update(&ticket.key, update)).unwrap();
        }
        if at + 2 < count {
            let title = format!("{}: the work (#{})", ticket.key, at + 1);
            git(&repo, &["commit", "-q", "--allow-empty", "-m", &title]);
            let work = NewWork {
                pr: Some(format!("https://github.com/o/r/pull/{}", at + 1)),
                branch: Some(format!("work-{at}")),
                state: Some("merged".to_owned()),
                commit: Some(git(&repo, &["rev-parse", "HEAD"])),
                ..NewWork::default()
            };
            block_on(engine.ticket_work(&ticket.key, work)).unwrap();
            let close = TicketClose {
                reason: "Done".to_owned(),
                ..TicketClose::default()
            };
            block_on(engine.ticket_close(&ticket.key, close)).unwrap();
        }
    }
    work::take();
    let page = block_on(engine.ticket_next(TicketQuery::default())).unwrap();
    let done = work::take();
    assert_eq!(page.items.len(), 1, "the one ready ticket of the chain");
    std::fs::remove_dir_all(&base).unwrap();
    done
}

#[test]
fn ticket_next_reads_in_proportion_to_the_board_and_runs_git_a_fixed_number_of_times() {
    let small = next_on_a_chain("next-work-small", 8);
    let large = next_on_a_chain("next-work-large", 16);

    assert!(
        large.reads <= 2 * small.reads + 8,
        "reads grow faster than the board: {} for 8 tickets, {} for 16",
        small.reads,
        large.reads
    );
    assert!(
        large.git <= 6 && small.git <= 6,
        "git runs grow with the work links: {} for 8 tickets, {} for 16",
        small.git,
        large.git
    );
}

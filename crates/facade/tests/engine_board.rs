//! NXS-651: the board on the seam (RFC 0014, "On the seam"): `Engine::board`, `board_entry`,
//! `board_for_ticket`, `board_post`, `board_reply`, `board_done`, `board_reopen`, `board_close`,
//! `board_priority`, `board_watch` and `repository_set_ticket_link`, each the counterpart of its
//! `nxs needs-owner` or `nxs repository set` command. A person's device may do everything; pm, an
//! agent, posts and replies for its repository and marks its own entry done or closed, and is
//! refused the rest. At the sync of a person's device, a repository in no group joins the
//! account's default coordination.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    init_with, set_relay, BoardFilter, BoardPost, DeviceKeys, Engine, EntryChange, EntryState,
    Error, GoalChoice, RelayUrl, Side, Turn,
};
use nexus_flow_store::config::Config;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::testing;
use nexus_flow_store::testing::relay::Relay;

/// A repository with a coordination space, set up by a person's device in `data/`, or by pm, an
/// agent paired into the device's account, in `agent/`.
struct Repo {
    base: PathBuf,
    data: &'static str,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        block_on(init_with(&base.join("repo"), options(&base.join("data")))).unwrap();
        Repo { base, data: "data" }.with_coordination()
    }

    fn agent(test: &str) -> Repo {
        let base = scratch(test);
        let device = options(&base.join("data"));
        let agent = options(&base.join("agent"));
        let DeviceKeys::File(keys) = &agent.keys else {
            panic!("a test keeps its keys in a file")
        };
        block_on(testing::paired_agent_data_dir(
            &device.data,
            device.keys.clone(),
            &agent.data,
            keys,
        ));
        block_on(init_with(&base.join("repo"), options(&base.join("agent")))).unwrap();
        Repo {
            base,
            data: "agent",
        }
        .with_coordination()
    }

    fn with_coordination(self) -> Repo {
        block_on(self.engine().coordination_create(Some("app"))).unwrap();
        self
    }

    fn engine(&self) -> Engine {
        block_on(Engine::open_with(
            &self.base.join("repo"),
            options(&self.base.join(self.data)),
        ))
        .unwrap()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn question(summary: &str) -> BoardPost {
    BoardPost {
        ticket: Some("NXS-651".to_owned()),
        summary: summary.to_owned(),
        goal: GoalChoice::NoGoal,
        ..BoardPost::default()
    }
}

fn board_code(result: Result<impl std::fmt::Debug, Error>) -> &'static str {
    match result {
        Err(Error::Board(e)) => e.code(),
        other => panic!("expected a board error, got {other:?}"),
    }
}

#[test]
fn a_person_posts_reads_replies_and_changes_an_entry() {
    let repo = Repo::new("engine-board-person");
    let engine = repo.engine();
    let own = block_on(engine.repository()).unwrap();

    let posted = block_on(engine.board_post(&own, question("Pick an option"))).unwrap();
    let key = posted.entry.key.clone();
    assert_eq!(posted.entry.state, EntryState::Open);

    let listed = block_on(engine.board(Some(&own), &BoardFilter::default())).unwrap();
    assert_eq!(listed.len(), 1);
    assert_eq!(listed[0].key, key);
    assert_eq!(
        block_on(engine.board_for_ticket("app", "NXS-651"))
            .unwrap()
            .len(),
        1
    );
    assert_eq!(block_on(engine.board_entry(&key)).unwrap().entry.key, key);

    let replied = block_on(engine.board_reply(Some(&own), &key, "Which one?")).unwrap();
    assert_eq!(replied.entry.turn, Some(Turn::Pm));
    assert_eq!(replied.thread[0].side, Side::Person);

    let prioritized =
        block_on(engine.board_priority(Some(&own), &key, 0, Some("Blocks G2"))).unwrap();
    assert_eq!(prioritized.entry.priority, 0);
    let done = block_on(engine.board_done(Some(&own), &key, None)).unwrap();
    assert_eq!(done.entry.state, EntryState::Done);
    let reopened = block_on(engine.board_reopen(Some(&own), &key, "Not answered")).unwrap();
    assert_eq!(reopened.entry.state, EntryState::Open);
    let closed = block_on(engine.board_close(Some(&own), &key, "Moot")).unwrap();
    assert_eq!(closed.entry.state, EntryState::Closed);
    assert_eq!(
        board_code(block_on(engine.board_reopen(Some(&own), &key, "Again"))),
        "board_transition_not_allowed"
    );

    drop(block_on(engine.board_watch(Some(&own), false)).unwrap());
    let linked =
        block_on(engine.repository_set_ticket_link(&own, "https://linear.app/nxs/issue/{ticket}"))
            .unwrap();
    assert_eq!(
        linked.ticket_link.as_deref(),
        Some("https://linear.app/nxs/issue/{ticket}")
    );
    assert_eq!(
        board_code(block_on(
            engine.repository_set_ticket_link(&own, "http://example.com/{ticket}")
        )),
        "ticket_link_invalid"
    );
}

#[test]
fn pm_posts_and_replies_and_closes_its_own_entry_but_changes_nothing_else() {
    let repo = Repo::agent("engine-board-agent");
    let pm = repo.engine();
    let own = block_on(pm.repository()).unwrap();

    let posted = block_on(pm.board_post(&own, question("Approve the plan"))).unwrap();
    let key = posted.entry.key.clone();
    assert_eq!(posted.entry.turn, Some(Turn::Owner));
    let replied = block_on(pm.board_reply(Some(&own), &key, "The plan is in the ticket")).unwrap();
    assert_eq!(replied.thread[0].side, Side::Pm);
    assert_eq!(replied.entry.turn, Some(Turn::Owner));

    assert_eq!(
        board_code(block_on(pm.board_priority(Some(&own), &key, 0, None))),
        "board_change_needs_a_person"
    );
    let done = block_on(pm.board_done(Some(&own), &key, Some("Answered"))).unwrap();
    assert_eq!(done.entry.state, EntryState::Done);
    assert_eq!(
        board_code(block_on(pm.board_reopen(Some(&own), &key, "Back"))),
        "board_change_needs_a_person"
    );
}

#[test]
fn a_repository_in_no_group_joins_the_default_coordination_at_a_persons_sync() {
    let base = scratch("engine-board-default");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init_with(&repo, setup.clone())).unwrap();
    let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    let url: RelayUrl = relay.url().parse().unwrap();
    set_relay(&setup, &url).unwrap();

    let mut engine = block_on(Engine::open_with(&repo, setup.clone())).unwrap();
    block_on(engine.sync(Some(Duration::from_secs(30)))).unwrap();
    drop(engine);

    let config = Config::read(&RepoRoot::find(&repo).unwrap()).unwrap();
    let default = config
        .coordination
        .expect("the sync joined the repository to the default coordination");
    let engine = block_on(Engine::open_with(&repo, setup.clone())).unwrap();
    let own = block_on(engine.repository()).unwrap();
    assert_eq!(own.name, "repo");
    let posted = block_on(engine.board_post(&own, question("Anything"))).unwrap();
    assert_eq!(posted.entry.space, default);
    let spaces = block_on(engine.spaces()).unwrap();
    assert!(spaces.iter().any(|s| s.to_string() == default));
    let mut watch = block_on(engine.board_watch(Some(&own), true)).unwrap();
    let first = block_on(watch.next()).unwrap().unwrap();
    assert_eq!(first.change, EntryChange::Snapshot);
    drop(watch);
    drop(engine);
    drop(relay);
    fs::remove_dir_all(&base).unwrap();
}

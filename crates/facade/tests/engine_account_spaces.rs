//! Every device of an account reaches every space of the account, spaces created later included
//! (G6, criterion 3; NXS-552). NoCentralDB adds the account's other devices to every space a
//! device of it administers (its RFC 0010, "Which spaces a new device joins"): when the device
//! creates the space, and at pairing. nexus-flow creates its spaces through that path, and writes
//! the other devices' role records beside the membership, so a device that never saw a space's id
//! finds it on its next sync, reads it, and holds the role its account holds there.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{init_with, set_relay, Engine, NewTicket, Options, SpaceId, TicketQuery};
use nexus_flow_store::testing::records_per_member;
use nexus_flow_store::testing::relay::Relay;

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "chore".to_owned(),
        title: title.to_owned(),
        description: "Written on the first device".to_owned(),
        ..NewTicket::default()
    }
}

/// The account's first device, with the space of the checkout `alpha`, syncing through a local
/// relay; the second device's data directory beside it, not yet paired.
struct Account {
    base: PathBuf,
    alpha: PathBuf,
    first: Options,
    second: Options,
    relay: Relay,
}

impl Account {
    fn new(test: &str) -> Account {
        let base = scratch(test);
        let alpha = base.join("repo");
        let first = options(&base.join("first-data"));
        let second = options(&base.join("second-data"));
        block_on(init_with(&alpha, first.clone())).unwrap();
        let relay = block_on(Relay::allowing(&first.data, first.keys.clone()));
        for setup in [&first, &second] {
            set_relay(setup, &relay.url().parse().unwrap()).unwrap();
        }
        let account = Account {
            base,
            alpha,
            first,
            second,
            relay,
        };
        account.sync_first(&account.alpha.clone());
        account
    }

    /// Creates the repository space of a new checkout `name` on the first device, as `nxs init`
    /// does, writes one ticket there and syncs it; gives its id.
    fn create_on_first(&self, name: &str) -> SpaceId {
        let repo = self.base.join(name);
        fs::create_dir_all(&repo).unwrap();
        let space = block_on(init_with(&repo, self.first.clone()))
            .unwrap()
            .space;
        let engine = block_on(Engine::open_with(&repo, self.first.clone())).unwrap();
        block_on(engine.ticket_create(ticket(&format!("Made in {name}")))).unwrap();
        drop(engine);
        self.sync_first(&repo);
        space.parse().unwrap()
    }

    fn sync_first(&self, repo: &Path) {
        let mut engine = block_on(Engine::open_with(repo, self.first.clone())).unwrap();
        block_on(engine.sync(WAIT)).unwrap();
    }

    /// Pairs the second device into the account through the first, as `nxs device join` and `nxs
    /// device pair` do, on a clone of `alpha`, and syncs the first device; gives the second
    /// device's member id.
    fn pair_second(&self) -> String {
        let requested = block_on(Engine::device_join_request_with(
            &self.alpha,
            self.second.clone(),
        ))
        .unwrap();
        let first = block_on(Engine::open_with(&self.alpha, self.first.clone())).unwrap();
        let paired = block_on(first.device_pair(&requested.invitation)).unwrap();
        drop(first);
        self.sync_first(&self.alpha.clone());
        block_on(Engine::device_join_complete_with(
            &self.alpha,
            self.second.clone(),
            &paired.answer,
        ))
        .unwrap();
        requested.member_id
    }

    /// The second device's engine on its clone of `alpha`, synced until every space its database
    /// holds is caught up.
    fn second_caught_up(&self) -> Engine {
        let mut engine = block_on(Engine::open_with(&self.alpha, self.second.clone())).unwrap();
        block_on(engine.sync(WAIT)).unwrap();
        block_on(engine.all_caught_up(WAIT)).unwrap();
        engine
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = &self.relay;
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The titles of the tickets of the space `engine` reads from.
fn titles(engine: &Engine) -> Vec<String> {
    let page = block_on(engine.tickets(TicketQuery::default())).unwrap();
    page.items.into_iter().map(|t| t.title).collect()
}

/// Reads `space` on `engine` and asserts it holds the ticket made there, and that `member` holds
/// the role `owner` there.
fn reads(engine: &mut Engine, space: SpaceId, name: &str, member: &str) {
    block_on(engine.read_space(space)).unwrap();
    assert_eq!(titles(engine), vec![format!("Made in {name}")], "{name}");
    let members = block_on(engine.members()).unwrap();
    let own = members
        .iter()
        .find(|m| m.member == member)
        .unwrap_or_else(|| panic!("the second device is a member of {name}"));
    assert_eq!(
        own.role.as_deref(),
        Some("owner"),
        "the second device holds its account's role in {name}"
    );
}

#[test]
fn a_space_created_after_the_second_device_paired_reaches_it() {
    let account = Account::new("account-spaces-later");
    let member = account.pair_second();
    drop(account.second_caught_up());

    let beta = account.create_on_first("beta");

    let mut second = account.second_caught_up();
    let listed = block_on(second.spaces()).unwrap();
    assert!(listed.contains(&beta), "the second device lists beta");
    reads(&mut second, beta, "beta", &member);
}

#[test]
fn a_device_paired_later_finds_every_space_on_its_first_sync() {
    let account = Account::new("account-spaces-first-sync");
    let beta = account.create_on_first("beta");
    let gamma = account.create_on_first("gamma");

    let member = account.pair_second();

    let mut second = account.second_caught_up();
    let listed = block_on(second.spaces()).unwrap();
    for space in [beta, gamma] {
        assert!(
            listed.contains(&space),
            "the second device lists every space"
        );
    }
    reads(&mut second, beta, "beta", &member);
    reads(&mut second, gamma, "gamma", &member);
}

#[test]
fn both_devices_writing_leave_one_record_per_member() {
    let account = Account::new("account-spaces-one-record");
    account.pair_second();
    drop(account.second_caught_up());
    account.create_on_first("beta");
    drop(account.second_caught_up());

    // The second device works in its own clone of beta, runs the setup's step that writes the
    // account's records, creates a space of its own, and syncs.
    let clone = account.base.join("beta-second");
    fs::create_dir_all(&clone).unwrap();
    fs::copy(
        account.base.join("beta/nexus-flow.toml"),
        clone.join("nexus-flow.toml"),
    )
    .unwrap();
    let mut second = block_on(Engine::open_with(&clone, account.second.clone())).unwrap();
    block_on(second.sync(WAIT)).unwrap();
    assert_eq!(block_on(second.device_write_account_records()).unwrap(), 0);
    drop(second);
    let gamma = account.base.join("gamma");
    fs::create_dir_all(&gamma).unwrap();
    block_on(init_with(&gamma, account.second.clone())).unwrap();
    for repo in [&clone, &gamma] {
        let mut engine = block_on(Engine::open_with(repo, account.second.clone())).unwrap();
        block_on(engine.sync(WAIT)).unwrap();
    }

    let beta = account.base.join("beta");
    account.sync_first(&beta);
    let counted = |repo: &Path, setup: &Options| {
        block_on(records_per_member(repo, &setup.data, setup.keys.clone()))
    };
    assert_eq!(counted(&beta, &account.first), vec![1, 1]);
    assert_eq!(counted(&clone, &account.second), vec![1, 1]);
}

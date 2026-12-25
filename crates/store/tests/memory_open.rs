//! The browser open (NXS-398, slice (b)): a member database in memory with a fresh identity of
//! its own, whose invitation and account fingerprint a person adds on their device with
//! `nxs member add <invitation> --role app --fingerprint <fp>`, and which then syncs that one
//! space through a token-gated relay and reads its tickets. Natively, against NoCentralDB's
//! in-process test relay, which, like manufakt.io's relay, takes new spaces only from the account
//! it allows: the in-memory member's own account space is refused there, and the wait for the
//! space it reads does not wait on that.

mod common;

use std::fs;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::record;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members;
use nexus_flow_store::memory::{self, CaughtUpError};
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::{self, NewTicket, TicketQuery};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

fn space_of(repo: &std::path::Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

/// A relay function that gives `url` before each connect, as manufakt.io's gives the relay URL
/// with a fresh token.
fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

#[test]
fn an_in_memory_member_added_as_app_syncs_the_space_and_reads_its_tickets() {
    let base = scratch("memory-open");
    let repo = base.join("repo");
    let device = data_dir(&base.join("device"));
    block_on(init(&repo, &device, keys(&device))).unwrap();
    let relay = TestRelay::start(Options::new().allow_identity(&identity(&device))).unwrap();
    sync::set_relay(&device, &relay.url().parse().unwrap()).unwrap();
    let opened = block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
    let epic = block_on(tickets::create(
        &opened,
        NewTicket {
            kind: "epic".to_owned(),
            title: "Browser".to_owned(),
            description: "The web app shows the tickets".to_owned(),
            ..NewTicket::default()
        },
    ))
    .unwrap();
    block_on(tickets::create(
        &opened,
        NewTicket {
            kind: "feature".to_owned(),
            title: "Show the tickets".to_owned(),
            description: "A list per epic".to_owned(),
            parent: Some(epic.key.clone()),
            ..NewTicket::default()
        },
    ))
    .unwrap();
    drop(opened);
    block_on(sync::sync(&repo, &device, keys(&device), WAIT)).unwrap();
    let space = space_of(&repo);

    let mut browser = block_on(memory::open(token_relay(relay.url().to_owned()))).unwrap();
    let invited = block_on(memory::invitation(&browser));
    assert!(!invited.invitation.is_empty());
    assert!(!invited.fingerprint.is_empty());
    assert_eq!(
        block_on(memory::spaces(&browser)).unwrap(),
        Vec::<SpaceId>::new(),
        "a fresh member holds no space a page shows: its own account space is not listed"
    );

    let early = block_on(memory::caught_up(
        &mut browser,
        space,
        Some(Duration::from_millis(500)),
    ));
    assert!(
        matches!(early, Err(CaughtUpError::TimedOut(_))),
        "it waits for the membership to arrive: {early:?}"
    );

    let opened = block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
    let added = block_on(members::add(
        &opened,
        &invited.invitation,
        "app",
        None,
        None,
        Some(&invited.fingerprint),
    ))
    .expect("the person adds the browser as app with its fingerprint");
    assert_eq!(added.role.as_deref(), Some("app"));
    let factory = block_on(record::read(&opened))
        .unwrap()
        .expect("init made the repository's factory space");
    drop(opened);
    block_on(sync::sync(&repo, &device, keys(&device), WAIT)).unwrap();

    block_on(memory::caught_up(&mut browser, space, WAIT)).expect("caught up");
    let mut expected = vec![space, factory];
    expected.sort_by_key(|s| s.to_string());
    assert_eq!(
        block_on(memory::spaces(&browser)).unwrap(),
        expected,
        "the space it was added to and caught up with, and its factory space, where an app reads"
    );
    let read = block_on(tickets::list(
        browser_on(&browser, space),
        TicketQuery::default(),
    ));
    let read = read.expect("the browser reads the space's tickets");
    let mut titles: Vec<&str> = read.items.iter().map(|t| t.title.as_str()).collect();
    titles.sort();
    assert_eq!(titles, ["Browser", "Show the tickets"]);
    let child = read.items.iter().find(|t| t.kind == "feature").unwrap();
    assert_eq!(child.parent.as_deref(), Some(epic.key.as_str()));
    assert_eq!(child.derived.ready, Some(true));
    assert_eq!(
        child.derived.on_main, None,
        "without a checkout, on main is not known"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

/// The browser's open, on the space it caught up with.
fn browser_on(browser: &opened::Opened, space: SpaceId) -> &opened::Opened {
    assert_eq!(browser.held(&space), Some(true));
    browser
}

#[test]
fn an_in_memory_member_reads_nothing_of_a_space_it_does_not_hold() {
    let mut browser = block_on(memory::open(token_relay("ws://127.0.0.1:9".to_owned()))).unwrap();
    let space: SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    block_on(memory::watch(&mut browser, space)).unwrap();
    assert_eq!(browser.held(&space), Some(false));
    let read = block_on(tickets::list(&browser, TicketQuery::default()));
    assert!(read.is_err(), "no repository space is held yet: {read:?}");
}

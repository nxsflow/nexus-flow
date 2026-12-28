//! One browser database for every space of its member (NXS-551): a member in memory that a
//! person added to two repository spaces, and with them to their coordination space, syncs all
//! of them in one wait, reads the tickets of whichever it is asked for, and lists each space it
//! holds with its kind and, for a repository space, the name the coordination space gives it.
//! Natively, against NoCentralDB's in-process test relay, as `memory_open.rs`.

mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members;
use nexus_flow_store::memory::{self, CaughtUpError};
use nexus_flow_store::memory_spaces::{self, Listed};
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::requests;
use nexus_flow_store::space::init;
use nexus_flow_store::space_kind::SpaceKind;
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

fn space_of(repo: &Path, key: &str) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with(key)).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

fn ticket(repo: &Path, device: &DataDir, title: &str) {
    let opened = block_on(opened::repository(repo, device, keys(device))).unwrap();
    block_on(tickets::create(
        &opened,
        NewTicket {
            kind: "feature".to_owned(),
            title: title.to_owned(),
            description: format!("{title}, for the board"),
            ..NewTicket::default()
        },
    ))
    .unwrap();
}

fn titles(browser: &opened::Opened) -> Vec<String> {
    let read = block_on(tickets::list(browser, TicketQuery::default())).unwrap();
    read.items.into_iter().map(|t| t.title).collect()
}

#[test]
fn one_member_in_memory_syncs_reads_and_names_every_space_it_was_added_to() {
    let base = scratch("memory-spaces");
    let (alpha, beta) = (base.join("repo"), base.join("beta"));
    fs::create_dir_all(&beta).unwrap();
    let device = data_dir(&base.join("device"));
    block_on(init(&alpha, &device, keys(&device))).unwrap();
    block_on(init(&beta, &device, keys(&device))).unwrap();
    let relay = TestRelay::start(Options::new().allow_identity(&identity(&device))).unwrap();
    sync::set_relay(&device, &relay.url().parse().unwrap()).unwrap();

    let mut opened = block_on(opened::repository(&alpha, &device, keys(&device))).unwrap();
    let group = block_on(requests::create(&mut opened, Some("alpha"))).unwrap();
    drop(opened);
    let mut opened = block_on(opened::repository(&beta, &device, keys(&device))).unwrap();
    block_on(requests::join(
        &mut opened,
        group.coordination,
        Some("beta"),
    ))
    .unwrap();
    drop(opened);
    ticket(&alpha, &device, "Alpha's ticket");
    ticket(&beta, &device, "Beta's ticket");
    let (a, b) = (
        space_of(&alpha, "repository"),
        space_of(&beta, "repository"),
    );

    let mut browser = block_on(memory::open(token_relay(relay.url().to_owned()))).unwrap();
    let invited = block_on(memory::invitation(&browser));
    block_on(memory_spaces::all_caught_up(&mut browser, WAIT))
        .expect("a member of no space yet is caught up with nothing to wait for");
    assert_eq!(block_on(memory_spaces::listed(&browser)).unwrap(), vec![]);

    for repo in [&alpha, &beta] {
        let opened = block_on(opened::repository(repo, &device, keys(&device))).unwrap();
        block_on(members::add(
            &opened,
            &invited.invitation,
            "app",
            None,
            None,
            Some(&invited.fingerprint),
        ))
        .expect("the person adds the browser as app with its fingerprint");
        drop(opened);
        block_on(sync::sync(repo, &device, keys(&device), WAIT)).unwrap();
    }

    let waited = block_on(memory_spaces::all_caught_up(&mut browser, WAIT));
    if let Err(error) = waited {
        panic!(
            "every space it was added to is caught up, of alpha {a}, beta {b} and the \
             coordination space {}: {error:?}",
            group.coordination
        );
    }
    let mut expected = vec![
        Listed {
            space: a,
            kind: Some(SpaceKind::Repository),
            name: Some("alpha".to_owned()),
            origin: None,
        },
        Listed {
            space: b,
            kind: Some(SpaceKind::Repository),
            name: Some("beta".to_owned()),
            origin: None,
        },
        Listed {
            space: group.coordination,
            kind: Some(SpaceKind::Coordination),
            name: None,
            origin: None,
        },
    ];
    expected.sort_by_key(|l| l.space.to_string());
    let (factories, listed): (Vec<Listed>, Vec<Listed>) = block_on(memory_spaces::listed(&browser))
        .unwrap()
        .into_iter()
        .partition(|l| l.kind == Some(SpaceKind::Factory));
    assert_eq!(
        listed, expected,
        "each space in the order of its id, a repository space named by the coordination space"
    );
    assert_eq!(
        factories.len(),
        3,
        "the factory space of each, listed with kind factory (RFC 0013): {factories:?}"
    );

    block_on(memory_spaces::read_from(&mut browser, b)).unwrap();
    assert_eq!(titles(&browser), ["Beta's ticket"]);
    block_on(memory_spaces::read_from(&mut browser, a)).unwrap();
    assert_eq!(titles(&browser), ["Alpha's ticket"]);
    block_on(memory_spaces::read_from(&mut browser, b)).unwrap();
    assert_eq!(titles(&browser), ["Beta's ticket"], "and back again");
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_wait_for_every_space_without_a_relay_times_out() {
    let mut browser = block_on(memory::open(token_relay("ws://127.0.0.1:9".to_owned()))).unwrap();
    let waited = block_on(memory_spaces::all_caught_up(
        &mut browser,
        Some(Duration::from_millis(300)),
    ));
    match waited {
        Err(CaughtUpError::TimedOut(behind)) => assert!(behind.spaces.is_empty()),
        other => panic!("expected a timeout, got {other:?}"),
    }
}

#[test]
fn reading_from_a_space_not_held_reads_nothing() {
    let mut browser = block_on(memory::open(token_relay("ws://127.0.0.1:9".to_owned()))).unwrap();
    let space: SpaceId = "0123456789abcdef0123456789abcdef".parse().unwrap();
    block_on(memory_spaces::read_from(&mut browser, space)).unwrap();
    assert!(block_on(tickets::list(&browser, TicketQuery::default())).is_err());
}

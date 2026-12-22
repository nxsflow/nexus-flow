//! `Engine::all_caught_up` (NXS-551) catches up with a space its member was added to while its
//! connection waited for the relay's answer to a request about another space (NXS-598): the relay
//! tells the member `added` once, and a connection that takes it in the middle of syncing another
//! space must still come to hold it. The valve in front of the relay holds the member's request
//! about the first space until the relay has added it to the second, as a loaded machine does.

mod common;

use std::fs;
use std::path::Path;
use std::time::{Duration, Instant};

use common::{block_on, options, scratch};
use nexus_flow_facade::{CaughtUpError, Engine, Error, Options, RelayError, SpaceId};
use nexus_flow_store::members;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::relay::Relay;
use nexus_flow_store::testing::valve::Valve;

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn space_of(repo: &Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

/// The device of `setup` adds the engine's member to the space of `repo` as app, and syncs.
fn add(repo: &Path, setup: &Options, invitation: &str, fingerprint: &str) {
    let opened = block_on(opened::repository(repo, &setup.data, setup.keys.clone())).unwrap();
    block_on(members::add(
        &opened,
        invitation,
        "app",
        None,
        None,
        Some(fingerprint),
    ))
    .expect("the person adds the engine's member as app with its fingerprint");
    drop(opened);
    block_on(sync::sync(repo, &setup.data, setup.keys.clone(), WAIT)).unwrap();
}

/// Whether the engine's wait still waits for `space`, not held yet: the engine has taken the
/// relay's `added` for it.
fn waits_for(engine: &mut Engine, space: SpaceId) -> bool {
    match block_on(engine.all_caught_up(Some(Duration::from_millis(200)))) {
        Err(Error::CaughtUp(CaughtUpError::TimedOut(behind))) => {
            behind.spaces.iter().any(|s| s.space == space && !s.held)
        }
        _ => false,
    }
}

#[test]
fn a_space_added_while_the_connection_waits_for_an_answer_is_caught_up() {
    let base = scratch("engine-caught-up-added");
    let (alpha, beta) = (base.join("repo"), base.join("beta"));
    fs::create_dir_all(&beta).unwrap();
    let setup = options(&base.join("data"));
    block_on(init(&alpha, &setup.data, setup.keys.clone())).unwrap();
    block_on(init(&beta, &setup.data, setup.keys.clone())).unwrap();
    let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    sync::set_relay(&setup.data, &relay.url().parse().unwrap()).unwrap();
    for repo in [&alpha, &beta] {
        block_on(sync::sync(repo, &setup.data, setup.keys.clone(), WAIT)).unwrap();
    }
    let valve = Valve::start(&relay.url());
    let url = valve.url();
    let mut engine = block_on(Engine::open_in_memory(move || {
        std::future::ready(Ok::<_, RelayError>(url.clone()))
    }))
    .unwrap();
    let invited = block_on(engine.invitation());
    block_on(engine.all_caught_up(WAIT)).expect("a member of no space is caught up");

    valve.close();
    add(&alpha, &setup, &invited.invitation, &invited.fingerprint);
    assert!(
        valve.holds_within(Duration::from_secs(30)),
        "the engine asks the relay about alpha, which the valve holds"
    );
    add(&beta, &setup, &invited.invitation, &invited.fingerprint);
    let b = space_of(&beta);
    let deadline = Instant::now() + Duration::from_secs(20);
    while !waits_for(&mut engine, b) {
        assert!(
            Instant::now() < deadline,
            "the relay tells the engine of beta"
        );
    }
    valve.open();

    let waited = block_on(engine.all_caught_up(WAIT));
    assert!(
        waited.is_ok(),
        "alpha {} and beta {b} are caught up: {waited:?}",
        space_of(&alpha)
    );
    drop(engine);
    fs::remove_dir_all(&base).unwrap();
}

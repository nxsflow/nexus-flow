//! A space created before factory spaces existed gets its factory space at the first sync of a
//! device of the account that holds it as admin (RFC 0013, "The factory space", **Creating it.**).

mod common;

use std::fs;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{set_relay, Engine, RelayUrl};
use nexus_flow_store::config::Config;
use nexus_flow_store::factory::record;
use nexus_flow_store::opened;
use nexus_flow_store::space;
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::testing::relay::Relay;

#[test]
fn an_older_space_gets_its_factory_space_at_the_admin_devices_sync() {
    let base = scratch("factory-space-sync");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    let older = block_on(space::create(
        &setup.data,
        setup.keys.clone(),
        SpaceKind::Repository,
    ))
    .unwrap();
    Config::new(&older.to_string()).write_new(&repo).unwrap();
    let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    let url: RelayUrl = relay.url().parse().unwrap();
    set_relay(&setup, &url).unwrap();
    let mut engine = block_on(Engine::open_with(&repo, setup.clone())).unwrap();

    let status = block_on(engine.sync(Some(Duration::from_secs(30)))).unwrap();

    assert_eq!(
        status.unconfirmed, 0,
        "the factory space's writes are synced too"
    );
    drop(engine);
    let opened = block_on(opened::repository(&repo, &setup.data, setup.keys.clone())).unwrap();
    let factory = block_on(record::read(&opened))
        .unwrap()
        .expect("the sync gave the space its factory space");
    drop(opened);
    let in_factory = block_on(opened::space(factory, None, &setup.data, setup.keys)).unwrap();
    assert_eq!(in_factory.kind(&factory), Some(SpaceKind::Factory));
    drop(in_factory);
    fs::remove_dir_all(&base).unwrap();
}

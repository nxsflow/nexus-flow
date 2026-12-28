//! A member's sync does not wait for a space `nexus-flow.toml` names beside the repository space
//! when this member was never added to it (NXS-652): a pm paired into the repository before the
//! coordination space existed is no member of it, and its sync ends once the rest is caught up,
//! naming the space in `not_added`, instead of waiting for it until it times out.
//!
//! The device and pm sync through NoCentralDB's in-process test relay, as
//! `engine_session_role.rs` does.

mod common;

use std::fs;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{set_relay, set_session_relay, Engine, RelayUrl, SpaceNotAdded};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::relay::Relay;

const WAIT: Duration = Duration::from_secs(30);

#[test]
fn a_pm_paired_before_the_coordination_space_syncs_and_names_it_as_not_added() {
    let base = scratch("sync-not-added");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    fs::create_dir_all(repo.join("factory/roles")).unwrap();
    fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    let _relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    let url: RelayUrl = _relay.url().parse().unwrap();
    set_relay(&setup, &url).unwrap();

    let pm_data = || options(&base.join("pm-data"));
    let started = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();
    let response = block_on(device.member_pair(&started.pairing_request)).unwrap();
    let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
    let pm = block_on(pm.as_session(started.session.clone())).unwrap();
    let completed = block_on(pm.session_complete_pairing(&response)).unwrap();
    drop(pm);
    block_on(device.member_add(&completed.invitation, "pm", None, None, None)).unwrap();
    let mut device = device;
    let coordination = block_on(device.coordination_create(Some("app"))).unwrap();
    block_on(device.sync(Some(WAIT))).unwrap();

    set_session_relay(&pm_data(), &started.session, &url).unwrap();
    let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
    let mut pm = block_on(pm.as_session(started.session.clone())).unwrap();
    let status = block_on(pm.sync(Some(WAIT))).expect("pm's sync ends");

    assert_eq!(
        status.not_added,
        vec![SpaceNotAdded {
            space: coordination.coordination,
            kind: "coordination",
        }]
    );
}

//! A pm paired into the repository before its coordination space existed (NXS-652).
//!
//! Its sync does not wait for the coordination space, which `nexus-flow.toml` names and which it
//! was never added to: it ends once the rest is caught up, naming the space in `not_added`,
//! instead of waiting for it until it times out. Once a person's device runs `member_add` with
//! pm's invitation again, pm is added to the coordination space, syncs it and writes there.
//!
//! The device and pm sync through NoCentralDB's in-process test relay, as
//! `engine_session_role.rs` does.

mod common;

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    set_relay, set_session_relay, Engine, GoalFilter, NewGoal, Options, RelayUrl, SessionId,
    SpaceNotAdded,
};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::relay::Relay;

const WAIT: Duration = Duration::from_secs(30);

/// A repository with pm paired and added, then a coordination space the device created and
/// synced.
struct Paired {
    base: PathBuf,
    device: Engine,
    pm: SessionId,
    invitation: String,
    coordination: String,
    _relay: Relay,
}

impl Paired {
    fn new(test: &str) -> Paired {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
        fs::create_dir_all(repo.join("factory/roles")).unwrap();
        fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
        let url: RelayUrl = relay.url().parse().unwrap();
        set_relay(&setup, &url).unwrap();

        let pm_data = options(&base.join("pm-data"));
        let started = block_on(Engine::session_start_pairing_with(&repo, pm_data)).unwrap();
        let device = block_on(Engine::open_with(&repo, setup)).unwrap();
        let response = block_on(device.member_pair(&started.pairing_request)).unwrap();
        let pm = block_on(Engine::open_with(&repo, options(&base.join("pm-data")))).unwrap();
        let pm = block_on(pm.as_session(started.session.clone())).unwrap();
        let completed = block_on(pm.session_complete_pairing(&response)).unwrap();
        drop(pm);
        block_on(device.member_add(&completed.invitation, "pm", None, None, None)).unwrap();
        let mut device = device;
        let coordination = block_on(device.coordination_create(Some("app"))).unwrap();
        block_on(device.sync(Some(WAIT))).unwrap();
        set_session_relay(&options(&base.join("pm-data")), &started.session, &url).unwrap();
        Paired {
            base,
            device,
            pm: started.session,
            invitation: completed.invitation,
            coordination: coordination.coordination.to_string(),
            _relay: relay,
        }
    }

    fn pm_data(&self) -> Options {
        options(&self.base.join("pm-data"))
    }

    /// An engine on pm's session.
    fn pm(&self) -> Engine {
        let repo = self.base.join("repo");
        let engine = block_on(Engine::open_with(&repo, self.pm_data())).unwrap();
        block_on(engine.as_session(self.pm.clone())).unwrap()
    }
}

#[test]
fn a_pm_paired_before_the_coordination_space_syncs_and_names_it_as_not_added() {
    let paired = Paired::new("sync-not-added");

    let status = block_on(paired.pm().sync(Some(WAIT))).expect("pm's sync ends");

    assert_eq!(
        status.not_added,
        vec![SpaceNotAdded {
            space: paired.coordination.parse().unwrap(),
            kind: "coordination",
        }]
    );
}

#[test]
fn a_pm_paired_before_the_coordination_space_writes_there_once_added_again() {
    let mut paired = Paired::new("sync-added-again");

    block_on(
        paired
            .device
            .member_add(&paired.invitation, "pm", None, None, None),
    )
    .expect("the device adds pm to the spaces it is missing");
    block_on(paired.device.sync(Some(WAIT))).unwrap();

    let mut pm = paired.pm();
    let status = block_on(pm.sync(Some(WAIT))).expect("pm's sync ends");
    assert_eq!(status.not_added, Vec::new());
    let goal = block_on(pm.goal_add(NewGoal {
        coordination: true,
        consumer: Some("app".to_owned()),
        title: "Proposed by pm".to_owned(),
        ..NewGoal::default()
    }))
    .expect("pm writes into the coordination space");
    let status = block_on(pm.sync(Some(WAIT))).expect("pm's goal is confirmed");
    assert!(status.refused.is_empty(), "{:?}", status.refused);
    block_on(paired.device.sync(Some(WAIT))).unwrap();
    let all = GoalFilter {
        all: true,
        ..GoalFilter::default()
    };
    let seen = block_on(paired.device.goals(&all)).unwrap();
    assert!(seen.iter().any(|g| g.id == goal.id), "{seen:?}");
}

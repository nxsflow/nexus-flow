//! A characterisation of NoCentralDB 0.6.0-beta.4, the current pin, and not a rule of nexus-flow
//! (NXS-607): a pm session's invitation from before its pairing cannot be added to a space, even
//! once a device of the account paired the session through the relay. That is why the browser
//! package has no `addSessionByInvitation` (RFC 0012, "If NOC-1004 is late: the invitation way"):
//! the invitation in the session's link waits to be paired and carries no certificate, the pair
//! adds an agent to no space, and `members().add` refuses an invitation without a certificate.
//!
//! NoCentralDB adds an agent into spaces at the pairing in NOC-1004 (0.7). This test is expected to
//! go red when the pin moves to a release that changes this; it is then removed, not adapted.

mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::pairing_requests;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nocentraldb::{AddMember, Db, ErrorCode, Invitation, OpenOptions, PairKind, Role};

const PIN: &str = "0.6.0-beta.4";

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

fn device(data: &DataDir, relay: Option<&str>) -> Db {
    let mut options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    if let Some(url) = relay {
        options = options.relay(url);
    }
    block_on(Db::open(options)).unwrap()
}

fn space_of(repo: &Path) -> nocentraldb::SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

#[test]
fn on_the_pin_a_paired_agents_waiting_invitation_is_refused_by_members_add() {
    let base = scratch("pin-agent-invitation");
    let repo = base.join("repo");
    let data = data_dir(&base.join("device"));
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let identity = device(&data, None).account().identity().unwrap();
    let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
    let url = relay.url().to_owned();
    sync::set_relay(&data, &url.parse().unwrap()).unwrap();
    // The account's pairing mailbox, which a device of the account publishes by following it.
    let mut opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    on_runtime(pairing_requests::follow(&mut opened, WAIT))
        .expect("the device follows its mailbox");
    drop(opened);

    on_runtime(async {
        let device = device(&data, Some(&url));
        let session = Db::open(
            OpenOptions::new(model::LOCK)
                .in_memory()
                .pairing()
                .agent()
                .relay(&url),
        )
        .await
        .unwrap();
        let text = session.invitation().await.to_string();
        let wait = session.account().wait_for_pairing(&identity).await.unwrap();

        let invitation: Invitation = text.parse().unwrap();
        let paired = device
            .account()
            .pair_through_relay(PairKind::Agent, &invitation)
            .await
            .expect("the device pairs the session as an agent");
        assert!(
            paired.added.is_empty(),
            "the pair adds an agent to no space"
        );
        wait.completed().await.expect("the session is paired");

        let space = device.spaces().get(space_of(&repo)).await.unwrap();
        let refused = space
            .members()
            .add(
                &invitation,
                AddMember {
                    role: Role::Admin,
                    fingerprint: None,
                },
            )
            .await
            .expect_err("the invitation from the link carries no certificate");
        assert_eq!(
            refused.code(),
            ErrorCode::InvalidCertificate,
            "on nocentraldb {PIN}: {refused}"
        );
    });
    drop(relay);
    fs::remove_dir_all(&base).unwrap();
}

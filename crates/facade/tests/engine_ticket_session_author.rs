//! A session member is a ticket's author (RFC 0002, "Who created a ticket"; RFC 0001, "Members",
//! "Reading and writing"; NXS-252): with `NXS_SESSION` set, `Engine::open` runs as the session's
//! member, and `Engine::ticket_create` and `Engine::ticket_update` record that member, not the
//! device, in `createdBy` and `updatedBy`.
//!
//! A role session gets the device's repository space only through a relay, and only an agent adds
//! a sub-agent: the device adds pm, pm adds the role session, and each syncs through NoCentralDB's
//! in-process test relay (NXS-228), as `engine_session_role.rs` does. The seam's
//! `Ticket` does not carry its authors; the store's test helper reads them as stored.
//!
//! This file's one test sets `NXS_SESSION` and `NXS_DATA_DIR`, so no other test in its process
//! reads the environment while it changes.

mod common;

use std::fs;
use std::path::Path;
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    set_relay, set_session_relay, Engine, Error, MemberKind, NewTicket, Options, SessionId,
    TicketUpdate,
};
use nexus_flow_store::member_select::RunAs;
use nexus_flow_store::space::init;
use nexus_flow_store::testing::authors::ticket_authors;
use nexus_flow_store::testing::relay::Relay;

/// How long a sync against the loopback relay may take before the test fails.
const WAIT: Duration = Duration::from_secs(30);

fn ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "feature".to_owned(),
        title: title.to_owned(),
        description: "Why it exists".to_owned(),
        ..NewTicket::default()
    }
}

/// An engine on pm's session `session`, in pm's data directory `pm_data`.
fn pm_session(repo: &Path, pm_data: Options, session: &SessionId) -> Engine {
    let engine = block_on(Engine::open_with(repo, pm_data)).unwrap();
    block_on(engine.as_session(session.clone())).unwrap()
}

#[test]
fn with_nxs_session_set_a_ticket_create_and_update_record_the_session_member() {
    let base = scratch("engine-ticket-session-author");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    fs::create_dir_all(repo.join("factory/roles")).unwrap();
    fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    fs::write(repo.join("factory/roles/coder.md"), "# Role: coder\n").unwrap();
    let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
    let url = relay.url().parse().unwrap();
    set_relay(&setup, &url).unwrap();

    // The device pairs pm and adds it, writes a ticket of its own and syncs.
    let pm_data = || options(&base.join("pm-data"));
    let pairing = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
    let mut device = block_on(Engine::open_with(&repo, setup.clone())).unwrap();
    let response = block_on(device.member_pair(&pairing.pairing_request)).unwrap();
    let pm = pm_session(&repo, pm_data(), &pairing.session);
    let paired = block_on(pm.session_complete_pairing(&response)).unwrap();
    drop(pm);
    block_on(device.member_add(&paired.invitation, "pm", None, None, None)).unwrap();
    let device_member = block_on(device.members())
        .unwrap()
        .into_iter()
        .find(|m| m.kind == MemberKind::Device)
        .expect("the device is a member")
        .member;
    let by_device = block_on(device.ticket_create(ticket("Written by the device"))).unwrap();
    block_on(device.sync(Some(WAIT))).unwrap();
    drop(device);

    // pm syncs, adds a role session and syncs the addition; the role session syncs.
    set_session_relay(&pm_data(), &pairing.session, &url).unwrap();
    let mut pm = pm_session(&repo, pm_data(), &pairing.session);
    block_on(pm.sync(Some(WAIT))).unwrap();
    let started = block_on(Engine::session_start_with(&repo, pm_data())).unwrap();
    let added = block_on(pm.member_add(&started.invitation, "coder", None, None, None)).unwrap();
    block_on(pm.sync(Some(WAIT))).unwrap();
    drop(pm);
    set_session_relay(&pm_data(), &started.session, &url).unwrap();

    // The role session, as NXS_SESSION names it, syncs, creates a ticket and updates the
    // device's.
    std::env::set_var("NXS_DATA_DIR", base.join("pm-data"));
    std::env::set_var("NXS_SESSION", started.session.as_str());
    let written = (|| {
        let mut session = block_on(Engine::open(&repo))?;
        block_on(session.sync(Some(WAIT)))?;
        let created = block_on(session.ticket_create(ticket("Written by the session")))?;
        let update = TicketUpdate {
            set: vec![("title".to_owned(), "Updated by the session".to_owned())],
            ..TicketUpdate::default()
        };
        block_on(session.ticket_update(&by_device.key, update))?;
        Ok::<_, Error>(created)
    })();
    std::env::remove_var("NXS_SESSION");
    std::env::remove_var("NXS_DATA_DIR");
    let created = written.unwrap();

    let as_session = || RunAs::Session(started.session.clone());
    let (created_by, updated_by) = block_on(ticket_authors(
        &repo,
        &pm_data().data,
        as_session(),
        &created.id,
    ));
    assert_ne!(added.member, device_member);
    assert_eq!(
        created_by,
        Some(added.member.clone()),
        "createdBy on create"
    );
    assert_eq!(
        updated_by,
        Some(added.member.clone()),
        "updatedBy on create"
    );
    let (created_by, updated_by) = block_on(ticket_authors(
        &repo,
        &pm_data().data,
        as_session(),
        &by_device.id,
    ));
    assert_eq!(created_by, Some(device_member), "createdBy after an update");
    assert_eq!(updated_by, Some(added.member), "updatedBy on update");
    fs::remove_dir_all(&base).unwrap();
}

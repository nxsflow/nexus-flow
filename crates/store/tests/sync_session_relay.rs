//! A role session reads the space after it syncs (RFC 0001, "Starting pm", "Starting a role
//! session"; NEX-100's second criterion, parked on NXS-228): the device adds pm, pm adds a role
//! session, each syncs through NoCentralDB's in-process test relay, and the role session then
//! reads what the device wrote.
//!
//! A session's member has no relay setting of its own yet (NXS-230), so `sync::sync` cannot run
//! as one: a session's database syncs here on the SDK, opened as the store opens it with the relay
//! added, and the store then opens it as the session, off the network, to write and read.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SessionId;
use nexus_flow_store::member_select::{RunAs, SessionFiles};
use nexus_flow_store::members;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::session;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::{self, NewTicket};
use nocentraldb::{Db, OpenOptions, SpaceId};

const WAIT: Duration = Duration::from_secs(30);

/// The repository space `nexus-flow.toml` in `repo` names.
fn space_of(repo: &Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    text.lines()
        .find(|l| l.starts_with("repository"))
        .and_then(|l| l.split('"').nth(1))
        .unwrap()
        .parse()
        .unwrap()
}

/// Opens the database of `session` in `data` on `relay` and keeps it open until it holds `space`,
/// is not behind and has nothing unconfirmed.
fn sync_session(data: &DataDir, session: &SessionId, relay: &TestRelay, space: SpaceId) {
    let files = SessionFiles::of(data, session);
    let options = OpenOptions::new(model::LOCK);
    let options = if files.is_agent() {
        options.agent()
    } else {
        options.sub_agent()
    };
    let options = options
        .path(&files.database)
        .key_file(&files.keys)
        .relay(&relay.url());
    let db = block_on(Db::open(options)).unwrap();
    let until = Instant::now() + WAIT;
    loop {
        let held = block_on(db.spaces().get(space))
            .ok()
            .map(|s| s.status().current())
            .is_some_and(|s| s.initial_sync_complete && s.behind == 0);
        if held && db.sync().current().unconfirmed == 0 {
            return;
        }
        assert!(Instant::now() < until, "the session never synced the space");
        thread::sleep(Duration::from_millis(100));
    }
}

fn as_session(repo: &Path, data: &DataDir, session: &SessionId) -> Opened {
    block_on(opened::repository_as(
        repo,
        data,
        RunAs::Session(session.clone()),
    ))
    .unwrap()
}

#[test]
fn a_role_session_pm_added_reads_the_space_after_it_syncs() {
    let base = scratch("e2e-session-reads");
    let repo: PathBuf = base.join("repo");
    let device = data_dir(&base.join("data"));
    let agents = data_dir(&base.join("pm-data"));
    block_on(init(&repo, &device, keys(&device))).unwrap();
    let space = space_of(&repo);
    fs::create_dir_all(repo.join("factory/roles")).unwrap();
    fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    fs::write(repo.join("factory/roles/coder.md"), "# Role: coder\n").unwrap();
    let options = OpenOptions::new(model::LOCK)
        .path(device.device())
        .key_file(device.root().join("device.keys"));
    let identity = block_on(Db::open(options))
        .unwrap()
        .account()
        .identity()
        .unwrap();
    let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
    sync::set_relay(&device, &relay.url().parse().unwrap()).unwrap();

    // pm is paired into the developer's account and added by the device.
    let pm = block_on(session::start_pairing(&repo, &agents)).unwrap();
    let opened = block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
    let response = block_on(members::pair(&opened, &pm.pairing_request)).unwrap();
    let pm_opened = as_session(&repo, &agents, &pm.session);
    let pm_started = block_on(session::complete_pairing(&pm_opened, &response)).unwrap();
    drop(pm_opened);
    block_on(members::add(
        &opened,
        &pm_started.invitation,
        "pm",
        None,
        None,
        None,
    ))
    .unwrap();
    let new = NewTicket {
        kind: "feature".to_owned(),
        title: "For the role session".to_owned(),
        description: "Written by the device".to_owned(),
        ..NewTicket::default()
    };
    let written = block_on(tickets::create(&opened, new)).unwrap();
    drop(opened);
    block_on(sync::sync(&repo, &device, keys(&device), Some(WAIT))).unwrap();

    // pm syncs, adds a role session and syncs the addition.
    sync_session(&agents, &pm.session, &relay, space);
    let coder = block_on(session::start(&repo, &agents)).unwrap();
    let pm_opened = as_session(&repo, &agents, &pm.session);
    block_on(members::add(
        &pm_opened,
        &coder.invitation,
        "coder",
        None,
        None,
        None,
    ))
    .unwrap();
    drop(pm_opened);
    sync_session(&agents, &pm.session, &relay, space);

    // The role session syncs and reads the space.
    sync_session(&agents, &coder.session, &relay, space);
    let opened = as_session(&repo, &agents, &coder.session);
    let read = block_on(tickets::show(&opened, &written.id))
        .expect("the role session reads the device's ticket after it synced");
    assert_eq!(read.title, "For the role session");
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

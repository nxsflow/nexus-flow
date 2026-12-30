//! NXS-668: two opens of one device's database that both write, then sync to a second device of
//! the same member through NoCentralDB's in-process test relay. Every process of a member opens
//! its one database (RFC 0001, "Sync runs while a database is open"), so two commands that overlap
//! and a watch that stays open beside commands write through separate handles.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::{self, NewTicket, Ticket, TicketUpdate};
use nocentraldb::{Db, OpenOptions, SpaceStatus};

/// How long a sync against the loopback relay may take before the test fails.
const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn raw(data: &DataDir) -> Db {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    block_on(Db::open(options)).unwrap()
}

/// The account identity of the device in `data`, as a relay's allowlist names it.
fn identity(data: &DataDir) -> String {
    raw(data)
        .account()
        .identity()
        .expect("the device has an account")
}

/// The repository space's status on the device in `data`, read from its own database.
fn status(data: &DataDir, space: &str) -> SpaceStatus {
    let db = raw(data);
    let space = block_on(db.spaces().get(space.parse().unwrap())).unwrap();
    space.status().current()
}

/// The space id `nexus-flow.toml` in `repo` names.
fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

/// A repository whose space the first device created, and a second device of the same
/// member, paired into the account, both synced once through `relay`.
struct TwoDevices {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    second: DataDir,
    space: String,
    _relay: TestRelay,
}

impl TwoDevices {
    fn new(test: &str) -> TwoDevices {
        let base = scratch(test);
        let repo = base.join("repo");
        let first = data_dir(&base.join("first"));
        let second = data_dir(&base.join("second"));
        block_on(init(&repo, &first, keys(&first))).unwrap();
        let requested = block_on(device_join::request(&repo, &second, keys(&second))).unwrap();
        let opened = block_on(opened::repository(&repo, &first, keys(&first))).unwrap();
        let paired = block_on(device_join::pair(&opened, &requested.invitation)).unwrap();
        drop(opened);
        block_on(device_join::complete(
            &repo,
            &second,
            keys(&second),
            &paired.answer,
        ))
        .unwrap();
        let relay = TestRelay::start(Options::new().allow_identity(&identity(&first))).unwrap();
        for data in [&first, &second] {
            sync::set_relay(data, &relay.url().parse().unwrap()).unwrap();
        }
        let space = space_of(&repo);
        let devices = TwoDevices {
            base,
            repo,
            first,
            second,
            space,
            _relay: relay,
        };
        devices.sync(&devices.first);
        devices.sync(&devices.second);
        devices
    }

    fn open(&self, data: &DataDir) -> Opened {
        block_on(opened::repository(&self.repo, data, keys(data))).unwrap()
    }

    fn sync(&self, data: &DataDir) -> sync::SyncStatus {
        block_on(sync::sync(&self.repo, data, keys(data), WAIT))
            .unwrap_or_else(|e| panic!("sync failed: {e}"))
    }

    /// Which of `written` the device in `data` does not read.
    fn missing(&self, data: &DataDir, written: &[Ticket]) -> Vec<String> {
        let opened = self.open(data);
        let missing = written
            .iter()
            .filter(|t| block_on(tickets::show(&opened, &t.id)).is_err())
            .map(|t| t.title.clone())
            .collect();
        drop(opened);
        missing
    }

    fn cleanup(self) {
        fs::remove_dir_all(&self.base).unwrap();
    }
}

fn create(opened: &Opened, title: &str) -> Ticket {
    let new = NewTicket {
        kind: "chore".to_owned(),
        title: title.to_owned(),
        description: "Written beside another open".to_owned(),
        ..NewTicket::default()
    };
    block_on(tickets::create(opened, new)).unwrap()
}

/// Prints what each device shows after the writes, checks that the member still works (both
/// devices write again and sync, and each reads every ticket, none parked, rejected or refused),
/// and returns how many changes the second device counts as equivocations, the same on the first
/// device and still after the further writes.
fn judge(devices: &TwoDevices, mut written: Vec<Ticket>, case: &str) -> usize {
    let first_sync = devices.sync(&devices.first);
    let second_sync = devices.sync(&devices.second);
    let on_first = status(&devices.first, &devices.space);
    let on_second = status(&devices.second, &devices.space);
    eprintln!("[{case}] first sync: {first_sync:?}");
    eprintln!("[{case}] second sync: {second_sync:?}");
    eprintln!("[{case}] first status: {on_first:?}");
    eprintln!("[{case}] second status: {on_second:?}");
    eprintln!(
        "[{case}] missing on second: {:?}",
        devices.missing(&devices.second, &written)
    );

    let opened = devices.open(&devices.first);
    written.push(create(&opened, &format!("{case}: first, afterwards")));
    drop(opened);
    let opened = devices.open(&devices.second);
    written.push(create(&opened, &format!("{case}: second, afterwards")));
    drop(opened);
    let first_after = devices.sync(&devices.first);
    let second_after = devices.sync(&devices.second);
    let first_again = devices.sync(&devices.first);
    eprintln!("[{case}] afterwards: first {first_after:?} second {second_after:?} first again {first_again:?}");
    let missing_first = devices.missing(&devices.first, &written);
    let missing_second = devices.missing(&devices.second, &written);
    let later_second = status(&devices.second, &devices.space);
    eprintln!(
        "[{case}] afterwards: missing on first {missing_first:?}, on second {missing_second:?}"
    );
    eprintln!(
        "[{case}] afterwards: equivocations on second {:?}, refused {:?}, rejected {:?}, parked {:?}",
        later_second.equivocations, later_second.refused, later_second.rejected, later_second.parked
    );

    assert_eq!(missing_first, Vec::<String>::new(), "[{case}] on first");
    assert_eq!(missing_second, Vec::<String>::new(), "[{case}] on second");
    // The member's rights stay: each device still holds the space as an admin, as before.
    let later_first = status(&devices.first, &devices.space);
    for status in [&on_first, &on_second, &later_first, &later_second] {
        assert_eq!(format!("{:?}", status.role), "Some(Admin)", "[{case}]");
    }
    for status in [&on_first, &later_second] {
        assert_eq!(status.equivocations, on_second.equivocations, "[{case}]");
        assert!(
            status.refused.is_empty() && status.rejected.is_empty() && status.parked.is_empty()
        );
    }
    on_second.equivocations.len()
}

/// Two opens of one process that overlap: A opens, B opens and writes, A writes. Across processes,
/// the write lock orders them (`write_lock.rs`).
#[test]
fn a_write_of_an_open_that_opened_before_another_open_wrote() {
    let devices = TwoDevices::new("seq-interleaved");
    let a = devices.open(&devices.first);
    let b = devices.open(&devices.first);
    let mut written = vec![create(&b, "interleaved: B")];
    drop(b);
    written.push(create(&a, "interleaved: A"));
    drop(a);
    // Two handles of one process: the write lock leaves them beside each other, and whether
    // the second write folds the first depends on timing, so the count is 2 or 0.
    let count = judge(&devices, written, "interleaved");
    assert!(count == 0 || count == 2, "[interleaved] {count}");
    devices.cleanup();
}

/// The same, where A wrote once before B opened, as a watch that already wrote does.
#[test]
fn a_write_of_an_open_that_wrote_before_another_open_wrote() {
    let devices = TwoDevices::new("seq-warm");
    let a = devices.open(&devices.first);
    let mut written = vec![create(&a, "warm: A first")];
    let b = devices.open(&devices.first);
    written.push(create(&b, "warm: B"));
    drop(b);
    written.push(create(&a, "warm: A again"));
    drop(a);
    // Two handles of one process: the write lock leaves them beside each other, and whether
    // the second write folds the first depends on timing, so the count is 2 or 0.
    let count = judge(&devices, written, "warm");
    assert!(count == 0 || count == 2, "[warm] {count}");
    devices.cleanup();
}

/// A watch that stays open and syncs beside commands, as `nxs sync --watch` does: W opens and
/// syncs, a command opens, writes and ends, W syncs again (and so could pull the command's change
/// back from the relay), then W writes, as `Engine::sync` can write the device's own records.
#[test]
fn a_write_of_a_watch_that_synced_after_a_command_wrote() {
    let devices = TwoDevices::new("seq-watch");
    let mut w = devices.open(&devices.first);
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    let c = devices.open(&devices.first);
    let mut written = vec![create(&c, "watch: command")];
    block_on(sync::wait(&mut devices.open(&devices.first), WAIT)).unwrap();
    drop(c);
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    written.push(create(&w, "watch: W"));
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    drop(w);
    assert_eq!(judge(&devices, written, "watch"), 0);
    devices.cleanup();
}

/// The watch case where W writes before its loop called `sync` again, while the command's change
/// is on the relay: whether W's open connection pulled it on its own within `pause`.
fn watch_writes_without_a_sync_between(pause: Duration, case: &str) {
    let devices = TwoDevices::new(case);
    let mut w = devices.open(&devices.first);
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    let mut c = devices.open(&devices.first);
    let mut written = vec![create(&c, &format!("{case}: command"))];
    block_on(sync::wait(&mut c, WAIT)).unwrap();
    drop(c);
    std::thread::sleep(pause);
    written.push(create(&w, &format!("{case}: W")));
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    drop(w);
    assert_eq!(judge(&devices, written, case), 0);
    devices.cleanup();
}

#[test]
fn a_watch_that_writes_at_once_after_a_command_synced() {
    watch_writes_without_a_sync_between(Duration::ZERO, "seq-watch-now");
}

#[test]
fn a_watch_that_writes_five_seconds_after_a_command_synced() {
    watch_writes_without_a_sync_between(Duration::from_secs(5), "seq-watch-later");
}

fn retitle(opened: &Opened, ticket: &Ticket, title: &str) {
    let update = TicketUpdate {
        set: vec![("title".to_owned(), title.to_owned())],
        ..TicketUpdate::default()
    };
    block_on(tickets::update(opened, &ticket.id, update)).unwrap();
}

fn title(devices: &TwoDevices, data: &DataDir, ticket: &Ticket) -> String {
    let opened = devices.open(data);
    let title = block_on(tickets::show(&opened, &ticket.id)).unwrap().title;
    drop(opened);
    title
}

/// One field edited by both opens in the interleaved order: A opens, B edits the title, A edits
/// the same title. Which edit each device reads, after both sync.
#[test]
fn one_field_edited_by_an_open_that_opened_before_another_open_edited_it() {
    let devices = TwoDevices::new("seq-same-field");
    let opened = devices.open(&devices.first);
    let ticket = create(&opened, "same field: original");
    drop(opened);
    devices.sync(&devices.first);
    devices.sync(&devices.second);

    let a = devices.open(&devices.first);
    let b = devices.open(&devices.first);
    retitle(&b, &ticket, "same field: B, earlier");
    drop(b);
    retitle(&a, &ticket, "same field: A, later");
    drop(a);
    devices.sync(&devices.first);
    devices.sync(&devices.second);
    devices.sync(&devices.first);

    let on_first = title(&devices, &devices.first, &ticket);
    let on_second = title(&devices, &devices.second, &ticket);
    let equivocations = status(&devices.second, &devices.space).equivocations;
    eprintln!("[same field] first reads {on_first:?}, second reads {on_second:?}, equivocations {equivocations:?}");
    assert!(matches!(equivocations.len(), 0 | 2), "{equivocations:?}");
    assert_eq!(on_first, "same field: A, later");
    assert_eq!(on_second, on_first, "both devices read the same edit");
    devices.cleanup();
}

//! NXS-668: commands that write one database at the same time wait for each other
//! (`nexus_flow_store::database_lock`). Two processes of one device write its database in the orders
//! that `concurrent_write_sequence.rs` shows, and the second device of the member counts no
//! equivocation after both devices sync. The second process is this test binary again, running
//! [`child_writes_a_ticket`] alone.
//!
//! The lock is a setting of the process, so this file holds one test that runs every case in turn.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::database_lock as write_lock;
use nexus_flow_store::device_join;
use nexus_flow_store::member_select::RunAs;
use nexus_flow_store::members;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::session;
use nexus_flow_store::space::init;
use nexus_flow_store::space::InitError;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::{self, NewTicket, Ticket};
use nocentraldb::{ChangeId, Db, OpenOptions};

/// How long a sync against the loopback relay may take before the test fails.
const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// The variables that tell [`child_writes_a_ticket`] what to do.
const CHILD_REPO: &str = "NXS668_CHILD_REPO";
const CHILD_DATA: &str = "NXS668_CHILD_DATA";
const CHILD_TITLE: &str = "NXS668_CHILD_TITLE";
const CHILD_WAIT: &str = "NXS668_CHILD_WAIT";

fn raw(data: &DataDir) -> Db {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    block_on(Db::open(options)).unwrap()
}

fn identity(data: &DataDir) -> String {
    raw(data)
        .account()
        .identity()
        .expect("the device has an account")
}

fn equivocations(data: &DataDir, space: &str) -> Vec<ChangeId> {
    let db = raw(data);
    let space = block_on(db.spaces().get(space.parse().unwrap())).unwrap();
    space.status().current().equivocations
}

fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

fn new_ticket(title: &str) -> NewTicket {
    NewTicket {
        kind: "chore".to_owned(),
        title: title.to_owned(),
        description: "Written beside another process".to_owned(),
        ..NewTicket::default()
    }
}

fn create(opened: &Opened, title: &str) -> Ticket {
    block_on(tickets::create(opened, new_ticket(title))).unwrap()
}

/// A repository whose space the first device created, and a second device of the same member,
/// both synced once through a test relay.
struct TwoDevices {
    base: PathBuf,
    repo: PathBuf,
    first: DataDir,
    second: DataDir,
    space: String,
    relay: TestRelay,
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
            relay,
        };
        devices.sync(&devices.first);
        devices.sync(&devices.second);
        devices
    }

    /// The two devices of [`FIXTURE`], their data and the repository copied into a scratch
    /// directory, syncing through a new test relay.
    fn from_fixture(test: &str) -> TwoDevices {
        let base = scratch(test);
        copy_dir(Path::new(FIXTURE), &base);
        let repo = base.join("repo");
        let first = data_dir(&base.join("first"));
        let second = data_dir(&base.join("second"));
        let relay = TestRelay::start(Options::new().allow_identity(&identity(&first))).unwrap();
        for data in [&first, &second] {
            sync::set_relay(data, &relay.url().parse().unwrap()).unwrap();
        }
        let space = space_of(&repo);
        TwoDevices {
            base,
            repo,
            first,
            second,
            space,
            relay,
        }
    }

    fn open(&self, data: &DataDir) -> Opened {
        block_on(opened::repository(&self.repo, data, keys(data))).unwrap()
    }

    fn sync(&self, data: &DataDir) {
        block_on(sync::sync(&self.repo, data, keys(data), WAIT))
            .unwrap_or_else(|e| panic!("sync failed: {e}"));
    }

    /// Starts this test binary again as a second process of the first device, which takes the
    /// lock, waiting at most `wait`, and writes a ticket titled `title`.
    fn child(&self, title: &str, wait: Duration) -> Child {
        self.child_with(title, &wait.as_secs().to_string())
    }

    /// [`TwoDevices::child`], with the wait as text: `off` for a child that takes no lock.
    fn child_with(&self, title: &str, wait: &str) -> Child {
        Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "child_writes_a_ticket",
                "--ignored",
                "--nocapture",
            ])
            .env(CHILD_REPO, &self.repo)
            .env(CHILD_DATA, self.first.root())
            .env(CHILD_TITLE, title)
            .env(CHILD_WAIT, wait)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap()
    }

    /// Points the first device at a relay that answers nothing, until [`TwoDevices::second_sees`]:
    /// its processes then learn each other's writes from the database file alone. On the relay, a
    /// change one process writes can reach another through it before that one writes, so whether
    /// two processes without the lock collide would depend on timing (NXS-675); a case with the
    /// lock would pass for the relay's sake.
    fn off_the_relay(&self) {
        sync::set_relay(&self.first, &"ws://127.0.0.1:9".parse().unwrap()).unwrap();
    }

    /// Syncs both devices, the first through the test relay again, and returns the equivocations
    /// the second device counts.
    fn second_sees(&self) -> Vec<ChangeId> {
        sync::set_relay(&self.first, &self.relay.url().parse().unwrap()).unwrap();
        self.sync(&self.first);
        self.sync(&self.second);
        equivocations(&self.second, &self.space)
    }

    fn cleanup(self) {
        fs::remove_dir_all(&self.base).unwrap();
    }
}

/// Two devices of one member whose space holds two changes under one sequence of the first
/// device: the control case's entries, written once by two processes with NoCentralDB
/// 0.7.0-beta.4, which numbered a change without reading what another process had committed
/// (NOC-1080). 0.7.0-beta.5 no longer writes such entries, and databases that hold them exist.
/// It holds the repository's `nexus-flow.toml` and both devices' data directories, each database
/// with its keys in a file beside it, generated for the fixture and belonging to no one; the
/// relay it synced through is gone, and [`TwoDevices::from_fixture`] starts a new one.
/// [`writes_the_two_entries_fixture`] made it, run once while the pin was 0.7.0-beta.4 (NXS-681):
/// `NXS_FIXTURE_OUT=<folder> cargo test -p nexus-flow-store --features test-support --test
/// write_lock -- --ignored --exact writes_the_two_entries_fixture`, then the folder's `repo`,
/// `first` and `second` without their `*.lock` files.
const FIXTURE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/two-entries");

fn copy_dir(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy_dir(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// What a child process printed and how it ended.
struct Ended {
    success: bool,
    stdout: String,
    stderr: String,
}

fn ended(child: Child) -> Ended {
    let output = child.wait_with_output().unwrap();
    Ended {
        success: output.status.success(),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
    }
}

/// The second process of a case: it does nothing unless the case started it.
#[test]
#[ignore = "a second process that `every_case` starts"]
fn child_writes_a_ticket() {
    let Some(repo) = std::env::var_os(CHILD_REPO) else {
        return;
    };
    let data = data_dir(Path::new(&std::env::var_os(CHILD_DATA).unwrap()));
    let title = std::env::var(CHILD_TITLE).unwrap();
    // "off": the child takes no lock, as every process did before NXS-668.
    if let Ok(wait) = std::env::var(CHILD_WAIT).unwrap().parse() {
        write_lock::enable(Duration::from_secs(wait), |database| {
            println!("child: waiting for {}", database.display());
        });
    }
    match block_on(opened::repository(Path::new(&repo), &data, keys(&data))) {
        Ok(opened) => {
            create(&opened, &title);
            println!("child: wrote {title}");
        }
        Err(InitError::Busy { waited, .. }) => {
            println!("child: busy after {}s", waited.as_secs());
            std::process::exit(3);
        }
        Err(e) => panic!("child: {e}"),
    }
}

/// Gives `child` time to find the lock held: a wait too short makes the case weaker, never wrong,
/// and the case checks that it waited.
fn until_waiting(child: &Child) {
    let _ = child;
    std::thread::sleep(Duration::from_secs(2));
}

#[test]
fn every_case() {
    write_lock::enable(Duration::from_secs(30), |_| {});
    without_the_lock_two_processes_of_beta_5_in_the_interleaved_order_count_no_equivocation();
    beside_two_entries_a_grant_and_a_removal_take_effect_on_both_devices();
    a_process_that_holds_the_lock_opens_the_database_again_without_waiting();
    an_open_for_reading_refuses_a_write();
    a_second_process_waits_for_the_first_and_then_fails_with_busy();
    two_processes_in_the_interleaved_order_count_no_equivocation();
    two_processes_in_the_warm_order_count_no_equivocation();
    a_handle_that_stays_open_writes_on_a_fresh_handle_and_counts_no_equivocation();
    a_handle_that_stays_open_keeps_syncing_after_another_handle_creates_a_space();
}

/// Without the lock, B writes while A is open, and then A writes. Up to NoCentralDB 0.7.0-beta.4, A
/// numbered its change as if B had not written, and off the relay they collided every time
/// (NXS-675); since 0.7.0-beta.5 a write reads what another process committed first (NOC-1080), so
/// they count none. This case shows that NoCentralDB keeps that up: the lock stays for a process
/// of an older version beside, and [`a_second_process_waits_for_the_first_and_then_fails_with_busy`]
/// proves the lock by itself.
fn without_the_lock_two_processes_of_beta_5_in_the_interleaved_order_count_no_equivocation() {
    let devices = TwoDevices::new("lock-off");
    devices.off_the_relay();
    let a = devices.open(&devices.first);
    let b = ended(devices.child_with("off: B", "off"));
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    create(&a, "off: A");
    drop(a);
    write_lock::stop_writing();
    assert_eq!(
        devices.second_sees(),
        Vec::new(),
        "NoCentralDB numbered a change without reading another process's (NOC-1080)"
    );
    devices.cleanup();
    reset_to_writing();
}

/// A: this process opens as a writer and keeps the lock until it stops writing. B, a second
/// process with a wait of one second, says that it waits and fails with `Busy`.
fn a_second_process_waits_for_the_first_and_then_fails_with_busy() {
    let devices = TwoDevices::new("lock-busy");
    let a = devices.open(&devices.first);
    let started = Instant::now();
    let b = ended(devices.child("busy: B", Duration::from_secs(1)));
    assert!(!b.success, "B wrote beside A: {}{}", b.stdout, b.stderr);
    assert!(b.stdout.contains("child: waiting for"), "{}", b.stdout);
    assert!(b.stdout.contains("child: busy after 1s"), "{}", b.stdout);
    assert!(started.elapsed() < Duration::from_secs(20));
    drop(a);
    write_lock::stop_writing();
    assert_eq!(
        titles(&devices),
        Vec::<String>::new(),
        "B wrote nothing while it waited"
    );
    let b = ended(devices.child("busy: B again", Duration::from_secs(5)));
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    assert!(
        !b.stdout.contains("waiting"),
        "nothing held it: {}",
        b.stdout
    );
    devices.cleanup();
    reset_to_writing();
}

/// The interleaved order of `concurrent_write_sequence.rs` across two processes: A opens, B starts
/// and waits for A's lock, A writes and ends, then B opens and writes.
fn two_processes_in_the_interleaved_order_count_no_equivocation() {
    let devices = TwoDevices::new("lock-interleaved");
    devices.off_the_relay();
    let a = devices.open(&devices.first);
    let b = devices.child("interleaved: B", Duration::from_secs(30));
    until_waiting(&b);
    create(&a, "interleaved: A");
    drop(a);
    let b = ended(b);
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    assert!(b.stdout.contains("child: waiting for"), "{}", b.stdout);
    assert_eq!(devices.second_sees(), Vec::new());
    devices.cleanup();
    reset_to_writing();
}

/// The warm order of `concurrent_write_sequence.rs` across two processes: A opens and writes, B
/// starts and waits, A writes again and ends, then B writes.
fn two_processes_in_the_warm_order_count_no_equivocation() {
    let devices = TwoDevices::new("lock-warm");
    devices.off_the_relay();
    let a = devices.open(&devices.first);
    create(&a, "warm: A first");
    let b = devices.child("warm: B", Duration::from_secs(30));
    until_waiting(&b);
    create(&a, "warm: A again");
    drop(a);
    let b = ended(b);
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    assert!(b.stdout.contains("child: waiting for"), "{}", b.stdout);
    assert_eq!(devices.second_sees(), Vec::new());
    devices.cleanup();
    reset_to_writing();
}

/// A handle that stays open to sync, as `nxs sync --watch` keeps one: W opens and stops writing,
/// a second process writes, and W writes on a fresh handle under the lock.
fn a_handle_that_stays_open_writes_on_a_fresh_handle_and_counts_no_equivocation() {
    let devices = TwoDevices::new("lock-watch");
    let mut w = devices.open(&devices.first);
    write_lock::stop_writing();
    w.let_go();
    let b = ended(devices.child("watch: command", Duration::from_secs(30)));
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    assert!(
        !b.stdout.contains("waiting"),
        "W holds no lock: {}",
        b.stdout
    );
    let (fresh, held) = block_on(w.fresh())
        .unwrap()
        .expect("a device's database opens again");
    create(&fresh, "watch: W");
    drop(fresh);
    drop(held);
    drop(w);
    assert_eq!(devices.second_sees(), Vec::new());
    devices.cleanup();
    reset_to_writing();
}

/// The titles of the tickets the first device's database holds.
fn titles(devices: &TwoDevices) -> Vec<String> {
    let opened = devices.open(&devices.first);
    let listed = block_on(tickets::list(&opened, tickets::TicketQuery::default())).unwrap();
    listed.items.into_iter().map(|t| t.title).collect()
}

/// Back to a process that writes, for the next case.
fn reset_to_writing() {
    write_lock::write_again();
}

/// A space another handle creates beside one that stays open, as `nxs init` or
/// `nxs space create-coordination` beside `nxs sync --watch`: the open handle does not know it, and
/// keeps syncing; a fresh handle opens beside it.
fn a_handle_that_stays_open_keeps_syncing_after_another_handle_creates_a_space() {
    let devices = TwoDevices::new("lock-new-space");
    let mut w = devices.open(&devices.first);
    write_lock::stop_writing();
    w.let_go();
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    let other = raw_with_relay(&devices.first);
    let created = block_on(other.spaces().create()).unwrap();
    drop(created);
    drop(other);
    for turn in 0..3 {
        block_on(sync::wait(&mut w, WAIT)).unwrap_or_else(|e| panic!("turn {turn}: {e}"));
    }
    let (fresh, held) = block_on(w.fresh())
        .unwrap()
        .expect("a device's database opens again");
    create(&fresh, "new space: W");
    drop(fresh);
    drop(held);
    block_on(sync::wait(&mut w, WAIT)).unwrap();
    drop(w);
    assert_eq!(devices.second_sees(), Vec::new());
    devices.cleanup();
    reset_to_writing();
}

/// The first device's database, syncing through the relay its settings name.
fn raw_with_relay(data: &DataDir) -> Db {
    let relay = nexus_flow_store::device::DeviceSettings::read(data)
        .unwrap()
        .relay
        .expect("a relay is set");
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"))
        .relay(relay.as_str());
    block_on(Db::open(options)).unwrap()
}

/// A process that holds the lock opens the same database again, as a second open, as a fresh
/// handle and once more after both: none waits for the process's own lock, and the lock is free
/// for another process once the last of them is gone.
fn a_process_that_holds_the_lock_opens_the_database_again_without_waiting() {
    let devices = TwoDevices::new("lock-self");
    let started = Instant::now();
    let first = devices.open(&devices.first);
    let second = devices.open(&devices.first);
    let (fresh, held) = block_on(first.fresh())
        .unwrap()
        .expect("a device's database opens again");
    let held_again = write_lock::hold(&devices.first.device()).unwrap();
    create(&fresh, "self: fresh");
    create(&second, "self: second");
    assert!(
        started.elapsed() < Duration::from_secs(10),
        "it waited for itself"
    );
    drop((fresh, held, held_again, second, first));
    // Closing the last handle frees the lock, in a process that still writes.
    let b = ended(devices.child("self: B", Duration::from_secs(5)));
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    assert!(
        !b.stdout.contains("waiting"),
        "the lock stayed held: {}",
        b.stdout
    );
    devices.cleanup();
    reset_to_writing();
}

/// A process that opens for reading takes no lock, and a write on its open is refused, so a
/// command that writes and is wrongly on the reading list fails instead of writing unguarded.
fn an_open_for_reading_refuses_a_write() {
    let devices = TwoDevices::new("lock-reading");
    write_lock::reading();
    let opened = devices.open(&devices.first);
    let refused = block_on(tickets::create(&opened, new_ticket("reading: refused")))
        .expect_err("a write on an open for reading");
    assert!(
        refused.to_string().contains("opened for reading"),
        "{refused}"
    );
    let (fresh, held) = block_on(opened.fresh())
        .unwrap()
        .expect("a device's database opens again");
    create(&fresh, "reading: under the lock");
    drop((fresh, held, opened));
    devices.cleanup();
    reset_to_writing();
}

/// The member's rights beside two entries an older NoCentralDB wrote ([`FIXTURE`]): after them,
/// the first device grants the role `pm` to a third member, a session, and the second device
/// removes it again; each takes effect on both devices.
fn beside_two_entries_a_grant_and_a_removal_take_effect_on_both_devices() {
    let devices = TwoDevices::from_fixture("lock-rights");
    assert_eq!(
        devices.second_sees().len(),
        2,
        "two changes under one sequence"
    );

    let agents = data_dir(&devices.base.join("agents"));
    let pm = block_on(session::start_pairing(&devices.repo, &agents)).unwrap();
    let first = devices.open(&devices.first);
    let response = block_on(members::pair(&first, &pm.pairing_request)).unwrap();
    let pm_opened = block_on(opened::repository_as(
        &devices.repo,
        &agents,
        RunAs::Session(pm.session.clone()),
    ))
    .unwrap();
    let started = block_on(session::complete_pairing(&pm_opened, &response)).unwrap();
    drop(pm_opened);
    let added = block_on(members::add(
        &first,
        &started.invitation,
        "pm",
        None,
        None,
        None,
    ))
    .unwrap();
    drop(first);
    let role_on = |data: &DataDir| {
        let opened = devices.open(data);
        let listed = block_on(members::list(&opened)).unwrap();
        listed
            .into_iter()
            .find(|m| m.member == added.member)
            .and_then(|m| m.role)
    };
    devices.second_sees();
    assert_eq!(role_on(&devices.first).as_deref(), Some("pm"));
    assert_eq!(role_on(&devices.second).as_deref(), Some("pm"), "the grant");

    let second = devices.open(&devices.second);
    block_on(members::remove(&second, &added.member)).unwrap();
    drop(second);
    devices.sync(&devices.second);
    devices.sync(&devices.first);
    assert_eq!(role_on(&devices.second), None);
    assert_eq!(role_on(&devices.first), None, "the removal");
    assert_eq!(
        equivocations(&devices.first, &devices.space).len(),
        2,
        "the two entries stay"
    );
    devices.cleanup();
    reset_to_writing();
}

/// Writes [`FIXTURE`] into `NXS_FIXTURE_OUT`: the control case's two entries, as NoCentralDB
/// 0.7.0-beta.4 wrote them. On a later pin it fails, since two processes no longer collide.
#[test]
#[ignore = "writes the fixture, on NoCentralDB 0.7.0-beta.4"]
fn writes_the_two_entries_fixture() {
    let Some(out) = std::env::var_os("NXS_FIXTURE_OUT") else {
        return;
    };
    write_lock::enable(Duration::from_secs(30), |_| {});
    let devices = TwoDevices::new("fixture");
    fs::create_dir_all(devices.repo.join("factory/roles")).unwrap();
    fs::write(devices.repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
    devices.off_the_relay();
    let a = devices.open(&devices.first);
    let b = ended(devices.child_with("rights: B", "off"));
    assert!(b.success, "{}{}", b.stdout, b.stderr);
    create(&a, "rights: A");
    drop(a);
    write_lock::stop_writing();
    assert_eq!(
        devices.second_sees().len(),
        2,
        "two changes under one sequence"
    );
    assert_eq!(equivocations(&devices.first, &devices.space).len(), 2);
    copy_dir(&devices.base, Path::new(&out));
    devices.cleanup();
}

//! A device of the account that pairs a new device catches up on the account's spaces first
//! (NXS-630), so the new device is added to every space of the account in the pairing itself: the
//! SDK adds it to the spaces the pairing device holds when it pairs, and a space the pairing device
//! has not synced yet, such as one made while it was closed, would reach the new device only once
//! the pairing device folded it, and not at all once it closed. Both ways a device pairs another
//! hold to it: through the relay with the scanned invitation (`memory_pairing::pair_through_relay`,
//! the browser's `pairThroughRelay`, and `device_join::pair_through_relay`, as `nxs sync`'s setup
//! pairs the browser), and by accepting a request by two typed words
//! (`pairing_requests`, as `nxs member requests` does, and `memory_pairing::accept`, as the
//! browser does). A catch-up that does not end in time refuses the pairing, naming the spaces
//! still behind.
//!
//! A hold in front of the relay keeps the late space from the pairing device for a while
//! (`testing::hold`).

mod common;

use std::fs;
use std::path::Path;
use std::sync::Arc;
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::memory::{self, CaughtUpError, Place};
use nexus_flow_store::memory_pairing;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_catch_up;
use nexus_flow_store::pairing_requests;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::hold::Hold;
use nexus_flow_store::testing::pairing::{Asking, Waiting};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// How long the hold keeps the late space from the pairing device once it asked for it: far
/// longer than a pairing takes, also one by typed words, so a device that pairs without catching
/// up pairs while it is held.
const HELD: Duration = Duration::from_secs(10);

/// How long the new device is given to list a space.
const LISTED: Duration = Duration::from_secs(15);

fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// The repository space `nexus-flow.toml` names in the checkout `repo`.
fn named(repo: &Path) -> SpaceId {
    let root = RepoRoot::find(repo).unwrap();
    Config::read(&root).unwrap().repository.parse().unwrap()
}

fn first(repo: &Path, data: &DataDir) -> Opened {
    block_on(opened::repository(repo, data, keys(data))).unwrap()
}

/// The browser database in `folder`, a device of the account, opened again through `url`.
fn browser(folder: &Path, url: String) -> Opened {
    block_on(memory::open_persistent(
        Place::Folder(folder),
        token_relay(url),
    ))
    .unwrap()
}

/// Waits until the relay confirmed every change `opened` wrote, such as those of a pairing: it
/// opens no space, so the wait is for its own changes alone.
fn confirmed(opened: &mut Opened) {
    on_runtime(sync::wait(opened, WAIT)).expect("the relay confirmed the changes");
}

/// Whether the device paired in `folder`, opened again through `url`, lists each of `spaces` as
/// open, not joining, within [`LISTED`].
fn lists_within(folder: &Path, url: &str, spaces: &[SpaceId]) -> bool {
    let options = OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .relay(url);
    on_runtime(async {
        let db = Db::open(options).await.expect("the paired database");
        db.sync().resume().await;
        let until = Instant::now() + LISTED;
        loop {
            let listed = db.spaces().list().await.unwrap_or_default();
            let open = |space: &SpaceId| {
                listed
                    .iter()
                    .any(|s| s.id.to_string() == space.to_string() && !s.joining)
            };
            if spaces.iter().all(open) {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
}

/// An account of a first device with a repository space, a browser paired into it that then
/// closed, and a second space the first device made while the browser was closed. `before_late`
/// runs once the browser is paired, before the late space is made, with the browser's folder, the
/// relay's URL and the account's identity, and what it gives is kept.
struct Account {
    base: std::path::PathBuf,
    relay: TestRelay,
    identity: String,
    repository: SpaceId,
    late: SpaceId,
    browser: std::path::PathBuf,
}

impl Account {
    fn new(test: &str) -> Account {
        Account::with(test, |_, _, _| ()).0
    }

    fn with<T>(test: &str, before_late: impl FnOnce(&Path, &str, &str) -> T) -> (Account, T) {
        let base = scratch(test);
        let data = data_dir(&base.join("first"));
        let repo = base.join("repo");
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let identity = {
            let options = OpenOptions::new(model::LOCK)
                .path(data.device())
                .key_file(data.root().join("device.keys"));
            let db = block_on(Db::open(options)).unwrap();
            db.account().identity().expect("the device has an account")
        };
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();

        let browser = base.join("browser");
        {
            let mut first = first(&repo, &data);
            on_runtime(pairing_requests::follow(&mut first, WAIT)).unwrap();
            let waiting = block_on(Waiting::device(&browser, &relay.url(), &identity));
            on_runtime(memory_pairing::pair_through_relay(
                &first,
                waiting.invitation(),
            ))
            .unwrap();
            waiting.outcome().unwrap();
            block_on(sync::wait(&mut first, WAIT)).unwrap();
        }
        let kept = before_late(&browser, &relay.url(), &identity);

        let late_repo = base.join("late");
        fs::create_dir_all(&late_repo).unwrap();
        block_on(init(&late_repo, &data, keys(&data))).unwrap();
        {
            let mut opened = first(&late_repo, &data);
            block_on(sync::wait(&mut opened, WAIT)).unwrap();
        }
        let account = Account {
            late: named(&late_repo),
            repository: named(&repo),
            base,
            relay,
            identity,
            browser,
        };
        (account, kept)
    }

    /// A hold in front of the relay that keeps the late space from whoever connects through it,
    /// and a thread that releases it [`HELD`] after the first request about it.
    fn hold(&self) -> (Arc<Hold>, thread::JoinHandle<()>) {
        let hold = Arc::new(Hold::start(&self.relay.url()));
        hold.hold_only(&[self.late]);
        let releasing = Arc::clone(&hold);
        let release = thread::spawn(move || {
            assert!(
                releasing.holds_within(WAIT.unwrap()),
                "the pairing device asks for the late space"
            );
            thread::sleep(HELD);
            releasing.release();
        });
        (hold, release)
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn a_pairing_through_the_relay_adds_the_new_device_to_a_space_not_synced_yet() {
    scanned("pairing-catch-up-relay", |browser, invitation| {
        on_runtime(memory_pairing::pair_through_relay(browser, invitation)).unwrap();
    });
}

#[test]
fn a_device_join_through_the_relay_adds_the_new_device_to_a_space_not_synced_yet() {
    // `device_join::pair_through_relay`, as `nxs sync`'s setup pairs the browser from the desktop.
    // A browser opens paused; following the mailbox resumes it, as nxs's database syncs.
    scanned("pairing-catch-up-device-join", |browser, invitation| {
        let _following = on_runtime(memory_pairing::follow(browser)).unwrap();
        on_runtime(device_join::pair_through_relay(browser, invitation)).unwrap();
    });
}

/// A waiting device's invitation, paired by the browser with `pair` once it opened again behind
/// the hold, adds the new device to both spaces.
fn scanned(test: &str, pair: impl FnOnce(&Opened, &str)) {
    let account = Account::new(test);
    let (hold, release) = account.hold();
    let new_device = account.base.join("new");
    let waiting = block_on(Waiting::device(
        &new_device,
        &account.relay.url(),
        &account.identity,
    ));
    {
        let mut browser = browser(&account.browser, hold.url());
        pair(&browser, waiting.invitation());
        confirmed(&mut browser);
    }
    waiting.outcome().unwrap();
    drop(waiting);
    release.join().unwrap();

    assert!(
        lists_within(&new_device, &account.relay.url(), &[account.repository]),
        "the new device is added to the space the browser holds"
    );
    assert!(
        lists_within(&new_device, &account.relay.url(), &[account.late]),
        "and to the one the browser had not synced, in the same pairing"
    );
}

#[test]
fn an_accepted_request_adds_the_new_device_to_a_space_not_synced_yet() {
    accepted_request("pairing-catch-up-request", |browser, [first, second]| {
        on_runtime(async {
            let requests = pairing_requests::follow(browser, WAIT).await.unwrap();
            let request = open_request(&requests).await;
            requests
                .accept(&request, [first.as_str(), second.as_str()])
                .await
                .unwrap();
        });
    });
}

#[test]
fn a_request_the_browser_accepts_adds_the_new_device_to_a_space_not_synced_yet() {
    accepted_request("pairing-catch-up-browser", |browser, [first, second]| {
        on_runtime(async {
            let incoming = first_request(browser).await;
            memory_pairing::accept(browser, &incoming, [first.as_str(), second.as_str()], &[])
                .await
                .unwrap();
        });
    });
}

/// A device's request, accepted by the browser with `accept` once it opened again behind the
/// hold, adds the new device to both spaces. The browser challenges the request before the late
/// space is made, and closes: the SDK keeps the challenge, and a challenge would wait for the
/// hold.
fn accepted_request(test: &str, accept: impl FnOnce(&mut Opened, [String; 2])) {
    let (account, (asking, words)) = Account::with(test, |browser, url, identity| {
        let new_device = browser.with_file_name("new");
        let asking = block_on(Asking::device(&new_device, url, identity));
        let browser = self::browser(browser, url.to_owned());
        let _following = on_runtime(memory_pairing::follow(&browser)).unwrap();
        let incoming = on_runtime(first_request(&browser));
        on_runtime(incoming.challenge()).unwrap();
        let words = shown(&asking);
        (asking, words)
    });
    let (hold, release) = account.hold();
    {
        let mut browser = browser(&account.browser, hold.url());
        // A browser opens paused; following the mailbox resumes it, as nxs's database syncs.
        let _following = on_runtime(memory_pairing::follow(&browser)).unwrap();
        accept(&mut browser, words);
        confirmed(&mut browser);
    }
    asking.outcome().unwrap();
    drop(asking);
    release.join().unwrap();

    let new_device = &account.base.join("new");
    assert!(
        lists_within(new_device, &account.relay.url(), &[account.repository]),
        "the new device is added to the space the browser holds"
    );
    assert!(
        lists_within(new_device, &account.relay.url(), &[account.late]),
        "and to the one the browser had not synced, in the same pairing"
    );
}

#[test]
fn a_catch_up_that_does_not_end_in_time_names_the_space_still_behind() {
    let account = Account::new("pairing-catch-up-timeout");
    let hold = Hold::start(&account.relay.url());
    hold.hold_only(&[account.late]);
    let browser = browser(&account.browser, hold.url());

    let refused = on_runtime(pairing_catch_up::caught_up(
        &browser,
        Duration::from_secs(2),
    ))
    .expect_err("the late space is held");
    let CaughtUpError::TimedOut(behind) = refused else {
        panic!("a timeout: {refused:?}");
    };
    assert!(
        behind.spaces.iter().any(|s| s.space == account.late),
        "it names the late space: {behind:?}"
    );
    drop(browser);
    hold.release();
}

/// The two words the asking side shows once the request was challenged.
fn shown(asking: &Asking) -> [String; 2] {
    std::thread::scope(|s| s.spawn(|| asking.challenged().words).join().unwrap())
}

/// The first request in the account's mailbox, as `opened`, following it, receives it.
async fn first_request(opened: &Opened) -> memory_pairing::Incoming {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let mut open = memory_pairing::open_requests(opened).unwrap();
        if !open.is_empty() {
            return open.remove(0);
        }
        assert!(Instant::now() < until, "no request arrived");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

async fn open_request(
    requests: &pairing_requests::PairingRequests<'_>,
) -> pairing_requests::PairingRequest {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let mut open = requests.open();
        if !open.is_empty() {
            return open.remove(0);
        }
        assert!(Instant::now() < until, "no request arrived");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

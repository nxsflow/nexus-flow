//! A pairing waits until the relay confirmed what it wrote (NXS-686): a device of the account,
//! opened as nxs opens it, that pairs a new device and closes right after the call returned leaves
//! the new device in the account's spaces, whichever way it paired: through the relay with the
//! scanned invitation (`device_join::pair_through_relay`, as `nxs sync`'s setup pairs the browser;
//! `memory_pairing::pair_through_relay`, as the browser's `pairThroughRelay` does), or by accepting
//! a request by two typed words (`pairing_requests`, as `nxs member requests` does). Before, the
//! call returned with those changes still unconfirmed, and they reached the new device only with
//! the next sync of the device, or never once its database was gone.

mod common;

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::device_join;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::memory;
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_requests;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::pairing::{Asking, Waiting};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// How long the new device is given to list a space.
const LISTED: Duration = Duration::from_secs(15);

fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

struct Device {
    base: PathBuf,
    repo: PathBuf,
    data: DataDir,
    relay: TestRelay,
    identity: String,
}

impl Device {
    fn new(test: &str) -> Device {
        let base = scratch(test);
        let repo = base.join("repo");
        let data = data_dir(&base.join("device"));
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let identity = {
            let options = OpenOptions::new(model::LOCK)
                .path(data.device())
                .key_file(data.root().join("device.keys"));
            let db = block_on(Db::open(options)).unwrap();
            db.account().identity().unwrap()
        };
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();
        let device = Device {
            base,
            repo,
            data,
            relay,
            identity,
        };
        let mut opened = device.opened();
        on_runtime(pairing_requests::follow(&mut opened, WAIT)).unwrap();
        device
    }
    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }
    fn repository(&self) -> SpaceId {
        let root = RepoRoot::find(&self.repo).unwrap();
        Config::read(&root).unwrap().repository.parse().unwrap()
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.base);
    }
}

fn lists_within(folder: &Path, url: &str, space: SpaceId) -> bool {
    let options = OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .relay(url);
    on_runtime(async {
        let db = Db::open(options).await.unwrap();
        db.sync().resume().await;
        let until = Instant::now() + LISTED;
        loop {
            let listed = db.spaces().list().await.unwrap_or_default();
            if listed
                .iter()
                .any(|s| s.id.to_string() == space.to_string() && !s.joining)
            {
                return true;
            }
            if Instant::now() >= until {
                return false;
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    })
}

fn token_relay(url: String) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

#[test]
fn a_device_that_closes_right_after_pairing_through_the_relay_leaves_the_new_device_in_its_spaces()
{
    let device = Device::new("pairing-confirmed-scan");
    let new = device.base.join("new");
    let waiting = block_on(Waiting::device(&new, &device.relay.url(), &device.identity));
    let paired = {
        let opened = device.opened();
        on_runtime(device_join::pair_through_relay(
            &opened,
            waiting.invitation(),
        ))
        .unwrap()
    };
    assert_eq!(
        paired.confirmation.unconfirmed, 0,
        "{:?}",
        paired.confirmation
    );
    assert!(paired.confirmation.confirmed());
    waiting.outcome().unwrap();
    assert!(waiting.lists_within(device.repository(), LISTED));
}

#[test]
fn a_device_that_closes_right_after_accepting_a_request_leaves_the_new_device_in_its_spaces() {
    let device = Device::new("pairing-confirmed-request");
    let new = device.base.join("new");
    let asking = block_on(Asking::device(&new, &device.relay.url(), &device.identity));
    let answered = {
        let mut opened = device.opened();
        let requests = on_runtime(pairing_requests::follow(&mut opened, WAIT)).unwrap();
        let request = on_runtime(async {
            let until = Instant::now() + Duration::from_secs(30);
            loop {
                let mut open = requests.open();
                if !open.is_empty() {
                    return open.remove(0);
                }
                assert!(Instant::now() < until, "no request arrived");
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        });
        on_runtime(request.challenge()).unwrap();
        let words = asking.challenged().words;
        on_runtime(requests.accept(&request, [words[0].as_str(), words[1].as_str()])).unwrap()
    };
    assert!(
        answered.confirmation.confirmed(),
        "{:?}",
        answered.confirmation
    );
    drop(asking);
    assert!(lists_within(&new, &device.relay.url(), device.repository()));
}

#[test]
fn a_device_that_closes_right_after_pairing_a_browser_leaves_the_browser_in_its_spaces() {
    let device = Device::new("pairing-confirmed-browser");
    let url = device.relay.url();
    on_runtime(async {
        let mut browser = memory_pairing::open(token_relay(url)).await.unwrap();
        let invitation = memory::invitation(&browser).await.invitation;
        let wait = memory_pairing::wait_for_pairing(&browser, &device.identity)
            .await
            .unwrap();
        {
            let opened = device.opened();
            memory_pairing::pair_through_relay(&opened, &invitation)
                .await
                .unwrap();
        }
        wait.completed().await.unwrap();
        memory_spaces::all_caught_up(&mut browser, WAIT)
            .await
            .unwrap();
        assert!(memory::spaces(&browser)
            .await
            .unwrap()
            .contains(&device.repository()));
    });
}

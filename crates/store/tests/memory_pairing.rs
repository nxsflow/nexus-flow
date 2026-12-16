//! The browser's pairing (NXS-535; RFC 0012, "What the browser package builds"): a database
//! opened for pairing holds no account until a device of the person's account pairs it through
//! the relay; its wait for that answer completes once the device paired it, and then it is a
//! device of that account. A wait can be withdrawn, after which a new one works at once; a second
//! wait while one is open is refused. Natively, in memory, against NoCentralDB's in-process test
//! relay; the browser opens the same database on OPFS.

mod common;

use std::fs;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::members;
use nexus_flow_store::memory;
use nexus_flow_store::memory_pairing::{self, PairingError};
use nexus_flow_store::model;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::pairing_requests;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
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

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A device of the person's account in `base`, syncing through a relay that allows its account,
/// which publishes the account's pairing mailbox by following its requests once.
struct Device {
    repo: std::path::PathBuf,
    data: DataDir,
    relay: TestRelay,
    identity: String,
}

impl Device {
    fn new(base: &std::path::Path) -> Device {
        let repo = base.join("repo");
        let data = data_dir(&base.join("device"));
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let identity = identity(&data);
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        sync::set_relay(&data, &relay.url().parse().unwrap()).unwrap();
        let device = Device {
            repo,
            data,
            relay,
            identity,
        };
        let mut opened = device.opened();
        on_runtime(async {
            pairing_requests::follow(&mut opened, WAIT)
                .await
                .expect("the device follows its mailbox");
        });
        device
    }

    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }
}

#[test]
fn a_database_opened_for_pairing_holds_no_account_until_it_is_paired() {
    let browser = block_on(memory_pairing::open(token_relay(
        "ws://127.0.0.1:9".to_owned(),
    )))
    .unwrap();
    assert_eq!(members::account_identity(&browser), None);
    let invited = block_on(memory::invitation(&browser));
    assert!(
        !invited.invitation.trim().is_empty(),
        "it has an invitation"
    );
}

#[test]
fn a_wait_completes_once_a_device_of_the_account_pairs_through_the_relay() {
    let base = scratch("memory-pairing-wait");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();
    let invitation = block_on(memory::invitation(&browser)).invitation;

    on_runtime(async {
        let wait = memory_pairing::wait_for_pairing(&browser, &device.identity)
            .await
            .expect("the browser waits for the account");
        assert!(!wait.until().is_empty(), "the wait says when it lapses");
        let opened = device.opened();
        let member = memory_pairing::pair_through_relay(&opened, &invitation)
            .await
            .expect("the device pairs the browser through the relay");
        assert_eq!(member.len(), 64, "the paired member's id: {member}");
        wait.completed().await.expect("the wait completes");
    });
    assert_eq!(
        members::account_identity(&browser).as_deref(),
        Some(device.identity.as_str()),
        "the browser is a device of the person's account"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_withdrawn_wait_expires_and_a_new_one_works_at_once() {
    let base = scratch("memory-pairing-withdraw");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let wait = memory_pairing::wait_for_pairing(&browser, &device.identity)
            .await
            .unwrap();
        let second = memory_pairing::wait_for_pairing(&browser, &device.identity).await;
        assert!(
            matches!(second, Err(PairingError::NotAllowed { .. })),
            "a second wait while one is open is refused: {second:?}"
        );
        wait.withdraw().await.expect("the wait is withdrawn");
        let ended = wait.completed().await;
        assert!(
            matches!(ended, Err(PairingError::Expired)),
            "a withdrawn wait expires: {ended:?}"
        );
        let again = memory_pairing::wait_for_pairing(&browser, &device.identity).await;
        assert!(again.is_ok(), "a new wait works at once: {again:?}");
    });
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_wait_for_an_identity_that_is_no_identity_is_refused() {
    let browser = block_on(memory_pairing::open(token_relay(
        "ws://127.0.0.1:9".to_owned(),
    )))
    .unwrap();
    let refused = on_runtime(memory_pairing::wait_for_pairing(&browser, "not hex"));
    assert!(
        matches!(refused, Err(PairingError::Invalid { .. })),
        "{refused:?}"
    );
}

/// The open requests `following` shows, once one arrived within 30 seconds.
async fn arrived(opened: &Opened) -> Vec<memory_pairing::Incoming> {
    let until = std::time::Instant::now() + Duration::from_secs(30);
    loop {
        let open = memory_pairing::open_requests(opened).expect("the device lists its requests");
        if !open.is_empty() || std::time::Instant::now() >= until {
            return open;
        }
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[test]
fn a_request_accepted_with_its_two_words_pairs_the_browser_into_the_account() {
    let base = scratch("memory-pairing-words");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let request = memory_pairing::request_pairing(&browser, &device.identity)
            .await
            .expect("the browser asks the account");
        assert_eq!(request.words().len(), 32, "the request shows its 32 words");
        assert!(!request.until().is_empty());
        let opened = device.opened();
        let _following = memory_pairing::follow(&opened)
            .await
            .expect("the device follows its mailbox");
        let open = arrived(&opened).await;
        assert_eq!(open.len(), 1, "the browser's request arrived");
        let incoming = &open[0];
        assert_eq!(incoming.kind(), "device");
        assert_eq!(incoming.fingerprint(), request.fingerprint());
        let [first, second] = incoming.challenge();
        let wrong = incoming.accept(["wrong", "words"]).await;
        assert!(
            matches!(wrong, Err(PairingError::Invalid { .. })),
            "wrong words are refused: {wrong:?}"
        );
        let words = request.words();
        incoming
            .accept([&words[first - 1], &words[second - 1]])
            .await
            .expect("the person typed the two words");
        request.completed().await.expect("the request completes");
    });
    assert_eq!(
        members::account_identity(&browser).as_deref(),
        Some(device.identity.as_str()),
        "the browser is a device of the person's account"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_declined_request_rejects_as_declined() {
    let base = scratch("memory-pairing-declined");
    let device = Device::new(&base);
    let browser = block_on(memory_pairing::open(token_relay(device.relay.url()))).unwrap();

    on_runtime(async {
        let request = memory_pairing::request_pairing(&browser, &device.identity)
            .await
            .unwrap();
        let opened = device.opened();
        let _following = memory_pairing::follow(&opened).await.unwrap();
        let open = arrived(&opened).await;
        open[0].decline().await.expect("the device declines");
        let declined = request.completed().await;
        assert!(
            matches!(declined, Err(PairingError::Declined)),
            "{declined:?}"
        );
    });
    assert_eq!(members::account_identity(&browser), None);
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_database_waiting_to_be_paired_follows_no_mailbox() {
    let browser = block_on(memory_pairing::open(token_relay(
        "ws://127.0.0.1:9".to_owned(),
    )))
    .unwrap();
    let refused = on_runtime(memory_pairing::follow(&browser));
    assert!(
        matches!(refused, Err(PairingError::NotAllowed { .. })),
        "{:?}",
        refused.map(|_| ())
    );
}

//! A browser that is not yet a device asks by itself and leaves nothing behind (NXS-608; RFC 0012,
//! "A browser that is not yet a device asks by itself" and "manufakt.io's constraints for the
//! page", point 3), tested natively through the seam against NoCentralDB's in-process test relay:
//! once its request is withdrawn, declined or no longer waits, the browser's database opened for
//! pairing is discarded, and an open request is withdrawn first, so the account's devices stop
//! showing it. A database a device of the account accepted is a device, also when the accept
//! arrived while the page ended its request, and is never discarded. The bindings then close and
//! delete the database (`discardPairing`, and the request's `withdraw()` and `completed()`).

use std::fs;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use nexus_flow_browser::{end_pairing, PairingEnd};
use nexus_flow_facade::{
    AccountPairingRequest, AccountRequest, AccountRequestsFollowing, DataDir, DeviceKeys, Engine,
    Options,
};
use nexus_flow_store::data_dir::Platform;
use nexus_flow_store::space::init;
use nexus_flow_store::sync;
use nexus_flow_store::testing::relay::Relay;

fn scratch(test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nxs-browser-{test}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(dir.join("repo")).unwrap();
    dir.canonicalize().unwrap()
}

fn options(path: &Path) -> Options {
    let root = path.to_path_buf();
    let data = DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| root.clone().into_os_string())
    })
    .unwrap();
    let keys = DeviceKeys::File(data.root().join("device.keys"));
    Options { data, keys }
}

/// The SDK's calls read Tokio's timers, so each test runs on a runtime of its own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

/// A device of the person's account, syncing through a relay that allows it, and the browser's
/// database opened for pairing beside it.
struct Account {
    base: PathBuf,
    repo: PathBuf,
    options: Options,
    relay: Relay,
    identity: String,
}

impl Account {
    fn new(test: &str) -> Account {
        let base = scratch(test);
        let repo = base.join("repo");
        let options = options(&base.join("data"));
        on_runtime(init(&repo, &options.data, options.keys.clone())).unwrap();
        let relay = on_runtime(Relay::allowing(&options.data, options.keys.clone()));
        sync::set_relay(&options.data, &relay.url().parse().unwrap()).unwrap();
        let mut device = on_runtime(Engine::open_with(&repo, options.clone())).unwrap();
        let identity = device.account_identity().unwrap();
        // Following the requests once, until the sync caught up, puts the account's mailbox
        // record at the relay.
        on_runtime(async {
            let _following = device
                .pairing_requests(Some(Duration::from_secs(30)))
                .await
                .unwrap();
        });
        drop(device);
        Account {
            base,
            repo,
            options,
            relay,
            identity,
        }
    }

    async fn device(&self) -> Engine {
        Engine::open_with(&self.repo, self.options.clone())
            .await
            .unwrap()
    }

    /// The browser's database opened for pairing, which holds no account yet.
    async fn browser(&self) -> Engine {
        let url = self.relay.url();
        Engine::open_for_pairing_in_memory(move || {
            let url = url.clone();
            async move { Ok(url) }
        })
        .await
        .unwrap()
    }
}

impl Drop for Account {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The browser's request, posted, and the device following its mailbox with the request as it
/// arrived there.
async fn asked(
    account: &Account,
    browser: &Engine,
    device: &Engine,
) -> (
    AccountPairingRequest,
    AccountRequestsFollowing,
    AccountRequest,
) {
    let request = browser
        .request_account_pairing(&account.identity)
        .await
        .expect("the browser asks the account");
    let following = device.follow_account_requests().await.unwrap();
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let mut open = device.account_requests().unwrap();
        if !open.is_empty() {
            return (request, following, open.remove(0));
        }
        assert!(Instant::now() < until, "no request arrived");
        tokio::time::sleep(Duration::from_millis(50)).await;
    }
}

#[test]
fn an_open_request_is_withdrawn_and_the_database_discarded() {
    let account = Account::new("pairing-end-open");
    on_runtime(async {
        let device = account.device().await;
        let browser = account.browser().await;
        let (request, _following, incoming) = asked(&account, &browser, &device).await;

        let end = end_pairing(&browser, Some(&request)).await;

        assert_eq!(end, Ok(PairingEnd::Discard));
        let challenged = incoming.challenge().await;
        assert!(
            challenged.is_err(),
            "the device's request no longer waits: {challenged:?}"
        );
    });
}

#[test]
fn a_request_the_page_withdrew_already_discards_the_database() {
    let account = Account::new("pairing-end-withdrawn");
    on_runtime(async {
        let device = account.device().await;
        let browser = account.browser().await;
        let (request, _following, _incoming) = asked(&account, &browser, &device).await;
        request.withdraw().await.expect("the page withdraws it");

        let end = end_pairing(&browser, Some(&request)).await;

        assert_eq!(end, Ok(PairingEnd::Discard));
    });
}

#[test]
fn a_declined_request_discards_the_database() {
    let account = Account::new("pairing-end-declined");
    on_runtime(async {
        let device = account.device().await;
        let browser = account.browser().await;
        let (request, _following, incoming) = asked(&account, &browser, &device).await;
        incoming.decline().await.expect("the device declines");
        let declined = request.completed().await;
        assert!(declined.is_err(), "{declined:?}");

        let end = end_pairing(&browser, Some(&request)).await;

        assert_eq!(end, Ok(PairingEnd::Discard));
        assert_eq!(browser.account_identity(), None);
    });
}

#[test]
fn a_request_accepted_while_the_page_ends_it_keeps_the_database_as_a_device() {
    let account = Account::new("pairing-end-accepted");
    on_runtime(async {
        let device = account.device().await;
        let browser = account.browser().await;
        let (request, _following, incoming) = asked(&account, &browser, &device).await;
        incoming.challenge().await.unwrap();
        let challenge = request.challenged().await.unwrap();
        let [first, second] = &challenge.words;
        incoming
            .accept([first, second])
            .await
            .expect("the person typed the two words on the device");

        // The page ends the request before its `completed()` took the answer.
        let end = end_pairing(&browser, Some(&request)).await;

        assert_eq!(end, Ok(PairingEnd::Device));
        assert_eq!(
            browser.account_identity().as_deref(),
            Some(account.identity.as_str()),
            "the browser is a device of the person's account, and stays"
        );
    });
}

#[test]
fn a_database_reopened_while_it_waits_is_discarded_without_a_request() {
    let account = Account::new("pairing-end-reopened");
    on_runtime(async {
        let browser = account.browser().await;

        assert_eq!(end_pairing(&browser, None).await, Ok(PairingEnd::Discard));
    });
}

#[test]
fn a_device_of_the_account_is_never_discarded() {
    let account = Account::new("pairing-end-device");
    on_runtime(async {
        let device = account.device().await;

        assert_eq!(end_pairing(&device, None).await, Ok(PairingEnd::Device));
    });
}

#[test]
fn a_request_that_ended_unaccepted_is_told_from_other_failures() {
    use nexus_flow_browser::ended_unaccepted;
    use nexus_flow_facade::{Error, PairingError};

    let ended = |e: PairingError| ended_unaccepted(&Error::RelayPairing(e));
    assert!(ended(PairingError::Declined));
    assert!(ended(PairingError::Lapsed));
    assert!(ended(PairingError::Withdrawn));
    assert!(ended(PairingError::Answered));
    assert!(ended(PairingError::NotWaiting {
        message: "no longer open".to_owned()
    }));
    assert!(
        !ended(PairingError::Database {
            message: "the database failed".to_owned()
        }),
        "a failure of the database keeps it"
    );
    assert!(
        !ended(PairingError::NotAllowed {
            message: "a request is open".to_owned()
        }),
        "a refused call keeps it"
    );
}

#[test]
fn open_for_pairing_replaces_only_a_database_left_waiting_by_an_earlier_load() {
    use nexus_flow_browser::replaced_at_open;
    use nexus_flow_facade::DatabaseKind;

    assert!(replaced_at_open(Some(DatabaseKind::Waiting)));
    assert!(!replaced_at_open(None), "nothing there to delete");
    assert!(
        !replaced_at_open(Some(DatabaseKind::Paired)),
        "a device of the account"
    );
    assert!(
        !replaced_at_open(Some(DatabaseKind::Account)),
        "the account's own database"
    );
}

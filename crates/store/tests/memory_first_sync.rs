//! The browser creates the account (NXS-572; RFC 0012, "When the browser creates the account"):
//! a database the browser opens with an account of its own holds no space yet (NoCentralDB creates
//! its account space when it first pairs another device), and its one sync without a space (`all_caught_up`, which `engine.sync()` without `spaceId` runs)
//! connects to the relay and resolves. Afterwards another device pairs into that account through
//! the relay: its wait finds the account's mailbox, and the browser's database pairs it. Natively,
//! in memory, against NoCentralDB's in-process test relay, whose allowlist stands in for the
//! admission manufakt.io's backend records (`relayApi.admission`); the browser opens the same
//! database on OPFS.

mod common;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::members;
use nexus_flow_store::memory;
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// A token-gated relay whose URL is set once the relay is started.
fn token_relay(url: Arc<OnceLock<String>>) -> TokenRelay {
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { url.get().cloned().ok_or(RelayError::Unavailable) }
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

#[test]
fn an_account_the_browser_created_syncs_once_and_then_pairs_another_device() {
    on_runtime(async {
        let url = Arc::new(OnceLock::new());
        let mut browser = memory::open(token_relay(url.clone())).await.unwrap();
        let identity = members::account_identity(&browser).expect("the browser holds an account");
        assert!(
            memory::spaces(&browser).await.unwrap().is_empty(),
            "the database holds only its account space"
        );
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        url.set(relay.url()).unwrap();

        memory_spaces::all_caught_up(&mut browser, WAIT)
            .await
            .expect("the one sync connects and resolves");

        let other = memory_pairing::open(token_relay(url.clone()))
            .await
            .unwrap();
        let invitation = memory::invitation(&other).await.invitation;
        let wait = memory_pairing::wait_for_pairing(&other, &identity)
            .await
            .expect("the other device's wait finds the account's mailbox");
        let member = memory_pairing::pair_through_relay(&browser, &invitation)
            .await
            .expect("the browser's database pairs the other device");
        assert_eq!(member.len(), 64, "the paired member's id: {member}");
        wait.completed()
            .await
            .expect("the other device's wait completes");
        assert_eq!(
            members::account_identity(&other).as_deref(),
            Some(identity.as_str()),
            "the other device is a device of the account the browser created"
        );
    });
}

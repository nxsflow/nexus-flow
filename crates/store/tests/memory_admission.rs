//! A repository space the browser created, admitted at its next sync (NXS-607; RFC 0012, "The
//! space, found or created"): the relay refuses the space's genesis with `not_allowed`, the SDK
//! fetches an admission for the account with the page's admission function and pushes the genesis
//! again. With an admission function that gives none, the sync of `engine.sync()` ends in a named
//! refusal, [`CaughtUpError::NotAdmitted`], instead of waiting turn after turn. Natively, in memory,
//! against NoCentralDB's in-process test relay, which signs admissions with `admit_any`.

mod common;

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::memory::{self, CaughtUpError};
use nexus_flow_store::memory_repository;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::origin::Origin;
use nexus_flow_store::token_relay::{RelayError, TokenRelay};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

/// The SDK's waits read Tokio's timers, so they run on a runtime of their own.
fn on_runtime<F: std::future::Future>(future: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .unwrap()
        .block_on(future)
}

fn project() -> Origin {
    Origin {
        host: "github.com".to_owned(),
        org: "NxsFlow".to_owned(),
        repo: "Admitted-Project".to_owned(),
    }
}

/// A browser database in memory with an account of its own, syncing through `relay`, which
/// admits no account by its identity, with `admission` as its admission function.
fn browser<A, AF>(relay: &TestRelay, admission: A) -> TokenRelay
where
    A: Fn(String) -> AF + Send + Sync + 'static,
    AF: std::future::Future<Output = Result<String, RelayError>> + 'static,
{
    let url = Arc::new(OnceLock::new());
    url.set(relay.url()).unwrap();
    TokenRelay::new(
        move || {
            let url = url.clone();
            async move { url.get().cloned().ok_or(RelayError::Unavailable) }
        },
        admission,
    )
}

#[test]
fn a_space_created_without_an_admission_ends_the_sync_with_a_named_refusal() {
    on_runtime(async {
        let relay = TestRelay::start(Options::new()).unwrap();
        let mut browser = memory::open(browser(&relay, |_identity| async {
            Err(RelayError::Unavailable)
        }))
        .await
        .unwrap();
        let created = memory_repository::create(&mut browser, &project())
            .await
            .unwrap();

        let waited = memory_spaces::all_caught_up(&mut browser, WAIT).await;
        match waited {
            Err(CaughtUpError::NotAdmitted { space, code }) => {
                assert_eq!(space, created);
                assert_eq!(code, "admission_failed");
            }
            other => panic!("a named refusal, not a wait: {other:?}"),
        }
    });
}

#[test]
fn a_space_created_with_an_admission_is_admitted_at_the_next_sync() {
    on_runtime(async {
        let relay = TestRelay::start(Options::new().admit_any()).unwrap();
        let admissions = relay.admissions();
        let mut browser = memory::open(browser(&relay, move |identity| {
            let answer = admissions(identity);
            async move { answer.await.map_err(|_| RelayError::Unavailable) }
        }))
        .await
        .unwrap();
        let created = memory_repository::create(&mut browser, &project())
            .await
            .unwrap();

        memory_spaces::all_caught_up(&mut browser, WAIT)
            .await
            .expect("the relay takes the admission and confirms the space");
        memory::caught_up(&mut browser, created, WAIT)
            .await
            .expect("the space is held and nothing of it is behind");
    });
}

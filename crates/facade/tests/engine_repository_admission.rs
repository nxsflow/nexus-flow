//! The admission function of the browser's openers (NXS-607; RFC 0012, "The space, found or
//! created"): `Engine::open_in_memory_with` takes, beside the relay URL function, the function the
//! SDK fetches an admission with when the relay refuses the genesis of a space the database
//! created, so the repository space `create_repository_space` creates is admitted at the next
//! sync. Without one, as `Engine::open_in_memory` opens, that sync ends in
//! `CaughtUpError::NotAdmitted` instead of waiting turn after turn.

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::block_on;
use nexus_flow_facade::{CaughtUpError, Engine, Error, RelayError, RepositoryOrigin};
use nexus_flow_store::testing::relay::Relay;

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn project() -> RepositoryOrigin {
    RepositoryOrigin {
        host: "github.com".to_owned(),
        org: "NxsFlow".to_owned(),
        repo: "Seam-Project".to_owned(),
    }
}

#[test]
fn a_space_the_browser_created_is_admitted_with_the_admission_function_it_was_opened_with() {
    let relay = Arc::new(Relay::admitting());
    let url = relay.url();
    let admitting = Arc::clone(&relay);
    let mut engine = block_on(Engine::open_in_memory_with(
        move || std::future::ready(Ok(url.clone())),
        move |identity: String| {
            std::future::ready(
                admitting
                    .admission(&identity)
                    .map_err(|_| RelayError::Unavailable),
            )
        },
    ))
    .unwrap();
    let created = block_on(engine.create_repository_space(&project())).unwrap();

    block_on(engine.all_caught_up(WAIT)).expect("the relay admits the space");
    block_on(engine.caught_up(created, WAIT)).expect("nothing of the space is behind");
}

#[test]
fn a_space_the_browser_created_without_an_admission_function_is_refused_by_name() {
    let relay = Relay::refusing();
    let url = relay.url();
    let mut engine = block_on(Engine::open_in_memory(move || {
        std::future::ready(Ok(url.clone()))
    }))
    .unwrap();
    let created = block_on(engine.create_repository_space(&project())).unwrap();

    match block_on(engine.all_caught_up(WAIT)) {
        Err(Error::CaughtUp(CaughtUpError::NotAdmitted { space, code })) => {
            assert_eq!(space, created);
            assert_eq!(code, "admission_failed");
        }
        other => panic!("a named refusal, not a wait: {other:?}"),
    }
}

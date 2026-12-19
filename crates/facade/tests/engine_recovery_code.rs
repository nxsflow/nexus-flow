//! `Engine::recovery_code` (NXS-572; RFC 0012, "When the browser creates the account"): an engine
//! on a database that created its account gives the account's recovery code until the person
//! confirmed it; one opened for pairing has none. The words and their confirmation are the
//! store's `memory_recovery.rs`.

mod common;

use common::block_on;
use nexus_flow_facade::{Engine, RelayError};

async fn nowhere() -> Result<String, RelayError> {
    Ok("ws://127.0.0.1:9".to_owned())
}

#[test]
fn an_engine_that_created_its_account_gives_its_recovery_code() {
    let engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let code = block_on(engine.recovery_code())
        .unwrap()
        .expect("the code of the account the database created");
    assert_eq!(code.words().len(), 12);
}

#[test]
fn an_engine_opened_for_pairing_has_no_recovery_code() {
    let engine = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    assert!(block_on(engine.recovery_code()).unwrap().is_none());
}

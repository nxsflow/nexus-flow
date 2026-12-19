//! The recovery code of an account the browser created (NXS-572; RFC 0012, "When the browser
//! creates the account"): a database opened with an account of its own gives its account's
//! recovery code, twelve words and the two positions the person types back, until the person
//! confirmed it with those two words; a database opened for pairing has none. Natively, in
//! memory; the browser opens the same database on OPFS. The words are the ones the database
//! drew, never written down here.

mod common;

use common::block_on;
use nexus_flow_store::memory;
use nexus_flow_store::memory_pairing;
use nexus_flow_store::memory_recovery::{self, RecoveryError};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};

fn nowhere() -> TokenRelay {
    TokenRelay::new(
        || async { Ok("ws://127.0.0.1:9".to_owned()) },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

#[test]
fn a_database_with_its_own_account_gives_its_recovery_code() {
    let browser = block_on(memory::open(nowhere())).unwrap();
    let code = block_on(memory_recovery::recovery_code(&browser))
        .unwrap()
        .expect("the database that created the account holds its code");
    let words = code.words();
    assert_eq!(words.len(), 12);
    assert!(words.iter().all(|w| !w.is_empty()), "twelve words");
    let [first, second] = code.challenge();
    assert!(
        (1..=12).contains(&first) && first < second && second <= 12,
        "two positions from 1 to 12, in order"
    );
}

#[test]
fn the_code_is_kept_until_the_person_confirms_it_with_two_of_its_words() {
    let browser = block_on(memory::open(nowhere())).unwrap();
    let code = block_on(memory_recovery::recovery_code(&browser))
        .unwrap()
        .unwrap();
    let words = code.words();
    let [first, second] = code.challenge();
    let wrong = words
        .iter()
        .find(|w| **w != words[first - 1])
        .copied()
        .unwrap();

    let refused = block_on(code.confirm([wrong, words[second - 1]]));
    assert!(
        matches!(refused, Err(RecoveryError::WrongWord { .. })),
        "{refused:?}"
    );
    assert!(
        block_on(memory_recovery::recovery_code(&browser))
            .unwrap()
            .is_some(),
        "a wrong word keeps the code"
    );

    block_on(code.confirm([words[first - 1], words[second - 1]])).unwrap();
    assert!(
        block_on(memory_recovery::recovery_code(&browser))
            .unwrap()
            .is_none(),
        "a confirmed code is forgotten"
    );
}

#[test]
fn a_database_opened_for_pairing_has_no_recovery_code() {
    let waiting = block_on(memory_pairing::open(nowhere())).unwrap();
    assert!(block_on(memory_recovery::recovery_code(&waiting))
        .unwrap()
        .is_none());
}

#[test]
fn the_code_prints_redacted() {
    let browser = block_on(memory::open(nowhere())).unwrap();
    let code = block_on(memory_recovery::recovery_code(&browser))
        .unwrap()
        .unwrap();
    assert_eq!(format!("{code:?}"), "RecoveryCode(redacted)");
}

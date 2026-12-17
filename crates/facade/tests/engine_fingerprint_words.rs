//! `Engine::account_fingerprint_words` and `Engine::account_fingerprint_words_match` (NXS-540):
//! a device of an account gives its account fingerprint as 32 words, and tells whether words at
//! three or more positions, counted from 1, are its own. A database waiting to be paired has no
//! words and matches none. Every account here is generated for the test.

mod common;

use common::block_on;
use nexus_flow_facade::{Engine, Error, PairingError, RelayError};

async fn nowhere() -> Result<String, RelayError> {
    Ok("ws://127.0.0.1:9".to_owned())
}

/// The words at `positions`, counted from 1, as the match takes them.
fn picked<'a>(words: &'a [String], positions: &[usize]) -> Vec<(usize, &'a str)> {
    positions
        .iter()
        .map(|&p| (p, words[p - 1].as_str()))
        .collect()
}

#[test]
fn a_device_of_an_account_gives_32_words_and_one_waiting_to_be_paired_none() {
    let device = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let waiting = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();

    let words = device
        .account_fingerprint_words()
        .expect("it holds an account");

    assert_eq!(words.len(), 32);
    assert!(words.iter().all(|w| !w.trim().is_empty()));
    assert_eq!(waiting.account_fingerprint_words(), None);
}

#[test]
fn its_own_words_match_ignoring_case_and_spaces() {
    let device = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let words = device.account_fingerprint_words().unwrap();
    let shouted: Vec<String> = words
        .iter()
        .map(|w| format!("  {} ", w.to_uppercase()))
        .collect();

    assert!(device
        .account_fingerprint_words_match(&picked(&words, &[3, 17, 32]))
        .unwrap());
    assert!(device
        .account_fingerprint_words_match(&picked(&shouted, &[1, 9, 20]))
        .unwrap());
}

#[test]
fn another_accounts_words_do_not_match() {
    let device = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let other = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let theirs = other.account_fingerprint_words().unwrap();
    let ours = device.account_fingerprint_words().unwrap();
    let positions: Vec<usize> = (1..=32).filter(|&p| theirs[p - 1] != ours[p - 1]).collect();

    let matched = device
        .account_fingerprint_words_match(&picked(&theirs, &positions[..3]))
        .unwrap();

    assert!(!matched);
}

#[test]
fn a_database_waiting_to_be_paired_matches_no_words() {
    let device = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let waiting = block_on(Engine::open_for_pairing_in_memory(nowhere)).unwrap();
    let words = device.account_fingerprint_words().unwrap();

    let matched = waiting
        .account_fingerprint_words_match(&picked(&words, &[2, 5, 8]))
        .unwrap();

    assert!(!matched);
}

#[test]
fn fewer_than_three_words_or_a_repeated_position_are_invalid() {
    let device = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let words = device.account_fingerprint_words().unwrap();

    for refused in [
        device.account_fingerprint_words_match(&picked(&words, &[4, 6])),
        device.account_fingerprint_words_match(&picked(&words, &[4, 4, 6])),
        device.account_fingerprint_words_match(&[(0, "a"), (1, "b"), (2, "c")]),
        device.account_fingerprint_words_match(&[(31, "a"), (32, "b"), (33, "c")]),
    ] {
        assert!(
            matches!(
                refused,
                Err(Error::RelayPairing(PairingError::Invalid { .. }))
            ),
            "{refused:?}"
        );
    }
}

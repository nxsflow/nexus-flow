//! `Engine::open_in_memory` (NXS-398, the browser open for manufakt.io): an engine on a member
//! database in memory, with a fresh identity whose invitation and account fingerprint a person
//! passes to `nxs member add --role app`; `Engine::caught_up` syncs one space by id and waits for
//! the membership to arrive first, and the tickets read answers from what it holds. The full
//! round through a relay is the store's `memory_open.rs`. `Engine::spaces` lists the spaces it
//! holds (NXS-522): none for a fresh one. `Engine::all_caught_up`, `Engine::read_space` and
//! `Engine::listed_spaces` serve one engine for every space (NXS-551); the round through a relay
//! is the store's `memory_spaces.rs`.

mod common;

use std::time::Duration;

use common::block_on;
use nexus_flow_facade::{CaughtUpError, Engine, Error, RelayError, SpaceId, TicketQuery};

/// A relay function that gives a URL nothing listens on.
async fn nowhere() -> Result<String, RelayError> {
    Ok("ws://127.0.0.1:9".to_owned())
}

#[test]
fn an_in_memory_engine_gives_its_invitation_with_the_account_fingerprint() {
    let engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let invited = block_on(engine.invitation());
    assert!(!invited.invitation.trim().is_empty());
    let blocks: Vec<&str> = invited.fingerprint.split_whitespace().collect();
    assert_eq!(blocks.len(), 12, "twelve blocks: {}", invited.fingerprint);
    let again = block_on(engine.invitation());
    assert_eq!(
        again, invited,
        "the same member until the engine is dropped"
    );
    let other = block_on(Engine::open_in_memory(nowhere)).unwrap();
    assert_ne!(
        block_on(other.invitation()).fingerprint,
        invited.fingerprint,
        "each open is a fresh identity"
    );
}

#[test]
fn caught_up_waits_for_the_membership_and_times_out_without_it() {
    let mut engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let space: SpaceId = "00112233445566778899aabbccddeeff".parse().unwrap();
    let waited = block_on(engine.caught_up(space, Some(Duration::from_millis(300))));
    match waited {
        Err(Error::CaughtUp(CaughtUpError::TimedOut(behind))) => {
            assert_eq!(behind.spaces.len(), 1);
            assert!(!behind.spaces[0].held);
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
    let read = block_on(engine.tickets(TicketQuery::default()));
    assert!(
        matches!(read, Err(Error::Ticket(_))),
        "a space not held reads as not held: {read:?}"
    );
}

#[test]
fn a_fresh_in_memory_engine_holds_no_space() {
    let engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    assert_eq!(
        block_on(engine.spaces()).unwrap(),
        Vec::<SpaceId>::new(),
        "its own account space is no space a page shows"
    );
}

#[test]
fn a_fresh_in_memory_engine_lists_no_space_by_name() {
    let engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    assert_eq!(block_on(engine.listed_spaces()).unwrap(), vec![]);
}

#[test]
fn a_wait_for_every_space_times_out_without_a_relay() {
    let mut engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let waited = block_on(engine.all_caught_up(Some(Duration::from_millis(300))));
    match waited {
        Err(Error::CaughtUp(CaughtUpError::TimedOut(behind))) => {
            assert!(behind.spaces.is_empty())
        }
        other => panic!("expected a timeout, got {other:?}"),
    }
}

#[test]
fn the_reads_answer_from_the_space_an_engine_reads_from() {
    let mut engine = block_on(Engine::open_in_memory(nowhere)).unwrap();
    let space: SpaceId = "00112233445566778899aabbccddeeff".parse().unwrap();
    block_on(engine.read_space(space)).unwrap();
    let read = block_on(engine.tickets(TicketQuery::default()));
    assert!(
        matches!(read, Err(Error::Ticket(_))),
        "a space not held reads as not held: {read:?}"
    );
}

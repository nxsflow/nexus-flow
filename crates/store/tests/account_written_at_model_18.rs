//! An account database written at model version 18 opens on this build's model and reads back
//! what it holds (NXS-578): the account, and a board, a repository space it created, with a ticket
//! in it. Model version 19 added `spaceMember.added` and `spaceMember.sessionName`, an additive
//! change the open applies inside the store, with nothing for a page to do. The fixture in
//! `tests/fixtures/account-model-18/` is the folder [`memory::open_persistent`] keeps a browser
//! database in, natively: `db/` and the keys in `member.keys` beside it. The browser keeps the same
//! database on OPFS, with its keys in IndexedDB. Its keys were generated for the fixture and belong
//! to no one.
//!
//! [`writes_the_fixture`] made it, run once on main at model version 18 (NoCentralDB
//! 0.7.0-alpha.16):
//! `NXS_FIXTURE_OUT=<folder> cargo test -p nexus-flow-store --test account_written_at_model_18 -- --ignored`.
//! It writes `expected.toml` beside the database, with the ids it holds, for the test that reads
//! it back. The test opens a copy, since opening moves the database to the newer model.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, scratch};
use nexus_flow_store::members;
use nexus_flow_store::memory::{self, Place};
use nexus_flow_store::memory_repository;
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::origin::Origin;
use nexus_flow_store::tickets::{self, NewTicket, TicketQuery};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};

const TITLE: &str = "A ticket written at model version 18";
const DESCRIPTION: &str = "Read back by every later model.";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/account-model-18")
}

/// A relay nothing listens on: the database keeps every change it writes, unconfirmed.
fn nowhere() -> TokenRelay {
    TokenRelay::new(
        || async { Ok("ws://127.0.0.1:9".to_owned()) },
        |_identity| async { Err(RelayError::Unavailable) },
    )
}

fn board() -> Origin {
    Origin {
        host: "github.com".to_owned(),
        org: "example".to_owned(),
        repo: "board".to_owned(),
    }
}

/// The model version of a model lock's text.
fn version(lock: &str) -> u64 {
    let lock: serde_json::Value = serde_json::from_str(lock).unwrap();
    lock["model"]["version"]
        .as_u64()
        .expect("the lock names its version")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// The value of `key = "…"` in `expected.toml`.
fn expected(key: &str) -> String {
    let text = fs::read_to_string(fixture().join("expected.toml")).unwrap();
    let line = text
        .lines()
        .find(|l| l.starts_with(&format!("{key} =")))
        .unwrap_or_else(|| panic!("expected.toml has no {key}"));
    line.split('"').nth(1).unwrap().to_owned()
}

#[test]
fn an_account_database_written_at_model_18_opens_and_reads_back_its_account_and_board() {
    assert_eq!(expected("model"), "18");
    assert!(
        version(model::LOCK) > 18,
        "this build's model is newer than the fixture's"
    );
    let base = scratch("account-model-18");
    let folder = base.join("browser");
    copy(&fixture().join("browser"), &folder);

    let mut opened = block_on(memory::open_persistent(Place::Folder(&folder), nowhere()))
        .expect("the account database written at model 18 opens");
    assert_eq!(
        members::account_identity(&opened).as_deref(),
        Some(expected("identity").as_str()),
        "the same account"
    );
    let found = block_on(memory_repository::find(&opened, &board())).unwrap();
    let space = expected("space");
    assert_eq!(
        found
            .own
            .iter()
            .map(ToString::to_string)
            .collect::<Vec<_>>(),
        vec![space.clone()],
        "the board the account created"
    );
    block_on(memory_spaces::read_from(&mut opened, found.own[0])).unwrap();
    let read = block_on(tickets::list(&opened, TicketQuery::default())).unwrap();
    let [ticket] = read.items.as_slice() else {
        panic!("one ticket, got {:?}", read.items);
    };
    assert_eq!(ticket.id, expected("ticket"));
    assert_eq!(ticket.key, expected("key"));
    assert_eq!(ticket.title, TITLE);
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

/// Writes the fixture into `NXS_FIXTURE_OUT`; see the module's comment.
#[test]
#[ignore = "writes the fixture; run once on the model it is named after"]
fn writes_the_fixture() {
    let out =
        PathBuf::from(std::env::var("NXS_FIXTURE_OUT").expect("NXS_FIXTURE_OUT names a folder"));
    let folder = out.join("browser");
    let mut opened = block_on(memory::open_persistent(Place::Folder(&folder), nowhere())).unwrap();
    let identity = members::account_identity(&opened).expect("the database created an account");
    let space = block_on(memory_repository::create(&mut opened, &board())).unwrap();
    let ticket = block_on(tickets::create(
        &opened,
        NewTicket {
            kind: "feature".to_owned(),
            title: TITLE.to_owned(),
            description: DESCRIPTION.to_owned(),
            ..NewTicket::default()
        },
    ))
    .unwrap();
    drop(opened);
    fs::write(
        out.join("expected.toml"),
        format!(
            "# What the account database in `browser/` holds, written with it at model version {model}.\n\
             model = \"{model}\"\n\
             identity = \"{identity}\"\n\
             space = \"{space}\"\n\
             ticket = \"{id}\"\n\
             key = \"{key}\"\n",
            model = version(model::LOCK),
            id = ticket.id,
            key = ticket.key,
        ),
    )
    .unwrap();
}

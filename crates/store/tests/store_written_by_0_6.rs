//! A store that NoCentralDB 0.6.0-beta.4 wrote opens on the pin this build carries and reads
//! back what it holds (NXS-578). The fixture in `tests/fixtures/store-0.6.0-beta.4/` is a
//! repository's `nexus-flow.toml` and its device's data directory, the database and the keys in a
//! file beside it, as `nxs init` and `nxs ticket create` leave them on a machine without a key
//! store: a repository space, one ticket in it, and the account the device holds. Its keys were
//! generated for the fixture and belong to no one.
//!
//! [`writes_the_fixture`] made it, run once on main while main pinned 0.6.0-beta.4:
//! `NXS_FIXTURE_OUT=<folder> cargo test -p nexus-flow-store --test store_written_by_0_6 -- --ignored`.
//! It writes `expected.toml` beside the store, with the ids the store holds, for the test that
//! reads it back. The test opens a copy, since opening adds what the newer database needs.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::space::init;
use nexus_flow_store::tickets::{self, NewTicket, TicketQuery};
use nocentraldb::{Db, OpenOptions};

const TITLE: &str = "A ticket written by 0.6.0-beta.4";
const DESCRIPTION: &str = "Read back by every later pin.";

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/store-0.6.0-beta.4")
}

/// The account the device in `data` holds, by its identity.
fn identity(data: &Path) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.join("device"))
        .key_file(data.join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account()
        .identity()
        .expect("the device holds an account")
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
fn a_store_written_by_0_6_0_beta_4_opens_and_reads_back_its_space_ticket_and_account() {
    let base = scratch("written-by-0-6");
    copy(&fixture(), &base);
    let (repo, data) = (base.join("repo"), base.join("data"));
    let device = data_dir(&data);

    let config = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    assert!(config.contains(&expected("space")), "{config}");

    let opened = block_on(opened::repository(&repo, &device, keys(&device)))
        .expect("the store 0.6.0-beta.4 wrote opens");
    let read = block_on(tickets::list(&opened, TicketQuery::default())).unwrap();
    let [ticket] = read.items.as_slice() else {
        panic!("one ticket, got {:?}", read.items);
    };
    assert_eq!(ticket.id, expected("ticket"));
    assert_eq!(ticket.key, expected("key"));
    assert_eq!(ticket.title, TITLE);
    assert_eq!(ticket.kind, "feature");
    drop(opened);

    assert_eq!(identity(&data), expected("identity"));
}

/// Writes the fixture into `NXS_FIXTURE_OUT`; see the module's comment.
#[test]
#[ignore = "writes the fixture; run once on the pin it is named after"]
fn writes_the_fixture() {
    let out =
        PathBuf::from(std::env::var("NXS_FIXTURE_OUT").expect("NXS_FIXTURE_OUT names a folder"));
    let (repo, data) = (out.join("repo"), out.join("data"));
    fs::create_dir_all(&repo).unwrap();
    let device = data_dir(&data);
    let report = block_on(init(&repo, &device, keys(&device))).unwrap();

    let opened = block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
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
            "# What the store in this folder holds, written with it by NoCentralDB 0.6.0-beta.4.\n\
             space = \"{}\"\nticket = \"{}\"\nkey = \"{}\"\nidentity = \"{}\"\n",
            report.space,
            ticket.id,
            ticket.key,
            identity(&data)
        ),
    )
    .unwrap();
}

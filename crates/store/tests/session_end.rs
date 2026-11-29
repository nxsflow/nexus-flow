//! Ending a role session (RFC 0001, "Ending a session's member"): `end` removes the session's own
//! member from the spaces it holds, and deletes its database and key file only once nothing it
//! wrote is left unconfirmed. A session's member has no relay setting yet (NEX-230), so it holds
//! no space here: no test relay brings it one (NEX-228). The refusal while writes are unconfirmed
//! is tested on a database that holds some, in the store's unit tests.

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::member_select::{RunAs, SessionFiles};
use nexus_flow_store::opened;
use nexus_flow_store::session::{self, SessionError};
use nexus_flow_store::space::{init, InitError};

#[test]
fn ending_a_session_deletes_its_database_and_key_file() {
    let base = scratch("session-end-deletes");
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let started = block_on(session::start(&base.join("repo"), &data)).unwrap();
    let opened = block_on(opened::repository_as(
        &base.join("repo"),
        &data,
        RunAs::Session(started.session.clone()),
    ))
    .unwrap();

    let ended = block_on(session::end(opened)).unwrap();

    assert_eq!(ended.session, started.session);
    let files = SessionFiles::of(&data, &started.session);
    assert!(!files.folder.exists(), "{files:?}");
    let again = block_on(opened::repository_as(
        &base.join("repo"),
        &data,
        RunAs::Session(started.session),
    ));
    assert!(
        matches!(again, Err(InitError::NoSession { .. })),
        "the ended session still runs"
    );
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_devices_member_is_not_a_session_to_end() {
    let base = scratch("session-end-device");
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    let opened = block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap();

    let ended = block_on(session::end(opened));

    assert!(matches!(ended, Err(SessionError::NotASession)), "{ended:?}");
    assert!(data.device().exists());
    fs::remove_dir_all(&base).unwrap();
}

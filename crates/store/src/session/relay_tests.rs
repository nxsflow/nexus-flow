//! Ending a session that has a relay (RFC 0001, "Ending a session's member"; NXS-310): `end`
//! leaves every space its member holds, the ad-hoc space pm gave it included, waits on the
//! session's relay until its writes are confirmed, and only then deletes the database and keys.
//! A wait that times out keeps them, and a member that is the last admin of a space it holds
//! leaves nothing. pm, once it has removed its role session, which deletes the ad-hoc space it
//! emptied (NXS-374), ends cleanly.
//!
//! The device adds pm, pm adds a role session, which gives it an ad-hoc space (NXS-342), and
//! every member syncs through NoCentralDB's in-process test relay.

use std::fs;
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::time::Duration;

use ncdb_relay_server::local::{Options, TestRelay};
use nocentraldb::{Db, OpenOptions};

use super::tests::{block_on, scratch};
use super::{delete, end, end_dropping_refused, leave, start, start_pairing, SessionError};
use crate::data_dir::{DataDir, Platform};
use crate::device::RelayUrl;
use crate::id::SessionId;
use crate::member_select::{RunAs, SessionFiles};
use crate::members::{self, ad_hoc};
use crate::model;
use crate::opened::{self, Opened};
use crate::session::complete_pairing;
use crate::space::{init, DeviceKeys};
use crate::sync;

const WAIT: Duration = Duration::from_secs(30);

/// A device, pm and a role session pm added, each synced through `relay`.
struct Factory {
    base: PathBuf,
    repo: PathBuf,
    device: DataDir,
    agents: DataDir,
    _relay: TestRelay,
    url: RelayUrl,
    pm: SessionId,
    coder: SessionId,
}

impl Factory {
    fn new(test: &str) -> Factory {
        let base = scratch(test);
        let repo = base.join("repo");
        let device = data(&base.join("data"));
        let agents = data(&base.join("pm-data"));
        block_on(init(&repo, &device, keys(&device))).unwrap();
        fs::create_dir_all(repo.join("factory/roles")).unwrap();
        fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        fs::write(repo.join("factory/roles/coder.md"), "# Role: coder\n").unwrap();
        let options = OpenOptions::new(model::LOCK)
            .path(device.device())
            .key_file(device.root().join("device.keys"));
        let identity = block_on(Db::open(options))
            .unwrap()
            .account()
            .identity()
            .unwrap();
        let relay = TestRelay::start(Options::new().allow_identity(&identity)).unwrap();
        let url: RelayUrl = relay.url().parse().unwrap();
        sync::set_relay(&device, &url).unwrap();

        let pm = block_on(start_pairing(&repo, &agents)).unwrap();
        let opened = block_on(opened::repository(&repo, &device, keys(&device))).unwrap();
        let response = block_on(members::pair(&opened, &pm.pairing_request)).unwrap();
        let pm_opened = as_session(&repo, &agents, &pm.session);
        let paired = block_on(complete_pairing(&pm_opened, &response)).unwrap();
        drop(pm_opened);
        block_on(members::add(
            &opened,
            &paired.invitation,
            "pm",
            None,
            None,
            None,
        ))
        .unwrap();
        drop(opened);
        block_on(sync::sync(&repo, &device, keys(&device), Some(WAIT))).unwrap();

        sync_session(&repo, &agents, &pm.session, &url);
        let coder = block_on(start(&repo, &agents)).unwrap();
        let pm_opened = as_session(&repo, &agents, &pm.session);
        block_on(members::add(
            &pm_opened,
            &coder.invitation,
            "coder",
            None,
            None,
            None,
        ))
        .unwrap();
        drop(pm_opened);
        sync_session(&repo, &agents, &pm.session, &url);
        sync_session(&repo, &agents, &coder.session, &url);

        Factory {
            base,
            repo,
            device,
            agents,
            _relay: relay,
            url,
            pm: pm.session,
            coder: coder.session,
        }
    }

    fn session(&self, session: &SessionId) -> Opened {
        as_session(&self.repo, &self.agents, session)
    }

    /// Moves `session`'s relay to a loopback port the returned listener holds and never answers
    /// on: a relay that does not answer. A relay that stopped would free its port, and another
    /// test's relay could bind it and answer the session's push (NXS-473); no other relay can bind
    /// this one while the listener lives.
    fn silence(&self, session: &SessionId) -> TcpListener {
        let silent = TcpListener::bind("127.0.0.1:0").unwrap();
        let url: RelayUrl = format!("ws://{}", silent.local_addr().unwrap())
            .parse()
            .unwrap();
        sync::set_session_relay(&self.agents, session, &url).unwrap();
        silent
    }

    /// The session's member id, from its own database.
    fn member(&self, session: &SessionId) -> String {
        let run_as = RunAs::Session(session.clone());
        block_on(sync::status_as(&self.repo, &self.agents, run_as))
            .unwrap()
            .member
            .expect("the session holds the repository space")
    }
}

impl Drop for Factory {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn data(path: &Path) -> DataDir {
    let path = path.to_path_buf();
    DataDir::resolve(Platform::Linux, move |name| {
        (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
    })
    .unwrap()
}

fn keys(data: &DataDir) -> DeviceKeys {
    DeviceKeys::File(data.root().join("device.keys"))
}

fn as_session(repo: &Path, data: &DataDir, session: &SessionId) -> Opened {
    block_on(opened::repository_as(
        repo,
        data,
        RunAs::Session(session.clone()),
    ))
    .unwrap()
}

fn sync_session(repo: &Path, data: &DataDir, session: &SessionId, relay: &RelayUrl) {
    sync::set_session_relay(data, session, relay).unwrap();
    let mut opened = as_session(repo, data, session);
    block_on(sync::wait(&mut opened, Some(WAIT))).expect("the session syncs through its relay");
}

/// The member ids of every ad-hoc space `opened` holds.
fn ad_hoc_members(opened: &Opened) -> Vec<String> {
    let mut ids = Vec::new();
    for space in block_on(ad_hoc::held(opened)).unwrap() {
        for member in block_on(space.members().list()).unwrap() {
            ids.push(member.id.to_string());
        }
    }
    ids
}

#[test]
fn a_session_leaves_every_space_it_holds_and_ends_once_its_relay_confirmed() {
    let f = Factory::new("session-end-leaves");
    let coder = f.member(&f.coder);
    let pm = f.session(&f.pm);
    assert!(
        ad_hoc_members(&pm).contains(&coder),
        "pm gave no ad-hoc space"
    );
    drop(pm);

    let ended = block_on(end(f.session(&f.coder), Some(WAIT))).unwrap();

    assert_eq!(ended.session, f.coder);
    let files = SessionFiles::of(&f.agents, &f.coder);
    assert!(!files.folder.exists(), "the database and keys were kept");
    block_on(sync::sync(&f.repo, &f.device, keys(&f.device), Some(WAIT))).unwrap();
    let device = block_on(opened::repository(&f.repo, &f.device, keys(&f.device))).unwrap();
    let listed = block_on(members::list(&device)).unwrap();
    assert!(
        listed.iter().all(|m| m.member != coder),
        "the session is still a member of the repository space: {listed:?}"
    );
    sync_session(&f.repo, &f.agents, &f.pm, &f.url);
    let pm = f.session(&f.pm);
    assert!(
        !ad_hoc_members(&pm).contains(&coder),
        "the session is still a member of its ad-hoc space"
    );
}

#[test]
fn a_wait_that_times_out_refuses_and_keeps_the_database_and_keys() {
    let f = Factory::new("session-end-timeout");
    let _silent = f.silence(&f.coder);

    let refused = block_on(end(f.session(&f.coder), Some(Duration::from_secs(1))));

    let Err(SessionError::NotConfirmed { unconfirmed, .. }) = &refused else {
        panic!("not refused: {refused:?}");
    };
    assert!(*unconfirmed > 0, "the leaving wrote nothing");
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("unconfirmed"), "{message}");
    assert!(message.contains("kept"), "{message}");
    let files = SessionFiles::of(&f.agents, &f.coder);
    assert!(files.database.exists(), "the database was deleted");
    assert!(files.keys.exists(), "the keys were deleted");
}

#[test]
fn the_last_admin_of_a_space_it_holds_leaves_nothing_and_is_refused() {
    let f = Factory::new("session-end-last-admin");

    let refused = block_on(end(f.session(&f.pm), Some(WAIT)));

    let Err(SessionError::LastAdmin { spaces }) = &refused else {
        panic!("not refused: {refused:?}");
    };
    let spaces = spaces.clone();
    assert_eq!(spaces.len(), 1, "{spaces:?}");
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("last admin"), "{message}");
    assert!(message.contains(&spaces[0].to_string()), "{message}");
    let status = block_on(sync::status_as(
        &f.repo,
        &f.agents,
        RunAs::Session(f.pm.clone()),
    ))
    .unwrap();
    assert_eq!(status.unconfirmed, 0, "pm wrote its leaving");
    assert!(SessionFiles::of(&f.agents, &f.pm).folder.exists());
}

#[test]
fn pm_that_removed_its_session_ends_and_its_ad_hoc_space_is_gone() {
    let f = Factory::new("session-end-pm-removed");
    let coder = f.member(&f.coder);
    let pm = f.session(&f.pm);
    let given = coder_space(&pm, &coder).expect("pm gave no ad-hoc space");
    block_on(members::remove(&pm, &coder)).unwrap();
    assert!(
        !ad_hoc_ids(&pm).contains(&given),
        "the ad-hoc space pm emptied is still one"
    );
    drop(pm);

    let ended = block_on(end(f.session(&f.pm), Some(WAIT))).unwrap();

    assert_eq!(ended.session, f.pm);
    assert!(
        !SessionFiles::of(&f.agents, &f.pm).folder.exists(),
        "the database and keys were kept"
    );
}

/// What a database that `drop` has not stopped syncing yet leaves behind, as under load
/// (NXS-431): pm's removal is still being pushed through its first handle while `end`'s handle
/// opens, which counts the removal as unconfirmed after the relay confirmed it (NXS-320). Its
/// leave makes the relay answer `not_member`, and the wait still opens the database again. The
/// first handle is dropped before `end` deletes, since the delete refuses a database open in
/// this process (NXS-475).
#[test]
fn a_session_ends_while_another_handle_of_its_database_still_syncs_its_last_writes() {
    let f = Factory::new("session-end-other-handle");
    let coder = f.member(&f.coder);
    let pm = f.session(&f.pm);
    block_on(members::remove(&pm, &coder)).unwrap();
    let second = f.session(&f.pm);
    drop(pm);

    let ended = block_on(end(second, Some(Duration::from_secs(10)))).unwrap();

    assert_eq!(ended.session, f.pm);
    assert!(
        !SessionFiles::of(&f.agents, &f.pm).folder.exists(),
        "the database and keys were kept"
    );
}

/// A relay that refuses every new space never knew the session's spaces, so it refuses every
/// write the session pushes, its leaving included (NXS-475). NoCentralDB beta.2 drops a refused
/// change out of `unconfirmed` (NOC-949), and `end` must still keep the database and keys.
#[test]
fn a_relay_that_refuses_the_sessions_spaces_keeps_its_database_and_keys() {
    let f = Factory::new("session-end-refused");
    let refusing = TestRelay::start(Options::new()).unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    sync::set_session_relay(&f.agents, &f.coder, &url).unwrap();

    let refused = block_on(end(f.session(&f.coder), Some(Duration::from_secs(10))));

    let Err(SessionError::Refused {
        changes, spaces, ..
    }) = &refused
    else {
        panic!("not refused: {refused:?}");
    };
    assert!(*changes > 0, "no change refused");
    assert!(!spaces.is_empty(), "no space named");
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("refused"), "{message}");
    assert!(message.contains("kept"), "{message}");
    let files = SessionFiles::of(&f.agents, &f.coder);
    assert!(files.database.exists(), "the database was deleted");
    assert!(files.keys.exists(), "the keys were deleted");
}

/// The delete itself refuses a database that reached a relay and holds writes no relay
/// confirmed, as NoCentralDB's delete-database call does without `discard_unconfirmed`, whatever
/// the checks before it found (NXS-475).
#[test]
fn the_delete_keeps_a_database_whose_writes_no_relay_confirmed() {
    let f = Factory::new("session-end-delete-unconfirmed");
    let _silent = f.silence(&f.coder);
    let opened = f.session(&f.coder);
    block_on(leave(&opened)).unwrap();
    assert!(
        opened.db().sync().current().unconfirmed > 0,
        "the leaving wrote nothing"
    );
    drop(opened);
    let files = SessionFiles::of(&f.agents, &f.coder);

    let refused = block_on(delete(&files, false));

    let message = refused.expect_err("deleted").to_string();
    assert!(message.contains("confirmed"), "{message}");
    assert!(files.database.exists(), "the database was deleted");
    assert!(files.keys.exists(), "the keys were deleted");
}

/// A delete NoCentralDB refuses after nexus-flow's own checks passed is a named session error,
/// not a failed open (NXS-475).
#[test]
fn a_delete_the_sdk_refuses_is_a_named_session_error() {
    let f = Factory::new("session-end-delete-named");
    let _silent = f.silence(&f.coder);
    let opened = f.session(&f.coder);
    block_on(leave(&opened)).unwrap();
    drop(opened);
    let files = SessionFiles::of(&f.agents, &f.coder);

    let refused = block_on(delete(&files, false));

    let Err(SessionError::NotDeleted { .. }) = &refused else {
        panic!("not a named refusal: {refused:?}");
    };
    let message = refused.unwrap_err().to_string();
    assert!(message.contains("kept"), "{message}");
    assert!(message.contains("unconfirmed"), "{message}");
}

/// A refusal names each change the relay refused, and says how to end the session anyway,
/// dropping them (NXS-477).
#[test]
fn a_refused_end_names_each_refused_change_and_the_way_out() {
    let f = Factory::new("session-end-refused-names");
    let refusing = TestRelay::start(Options::new()).unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    sync::set_session_relay(&f.agents, &f.coder, &url).unwrap();

    let refused = block_on(end(f.session(&f.coder), Some(Duration::from_secs(10))));

    let Err(SessionError::Refused { listed, .. }) = &refused else {
        panic!("not refused: {refused:?}");
    };
    assert!(!listed.is_empty(), "no refused change listed");
    let listed = listed.clone();
    let message = refused.unwrap_err().to_string();
    for change in &listed {
        assert!(message.contains(&change.change), "{message}");
        assert!(message.contains(&change.code), "{message}");
    }
    assert!(
        message.contains("nxs session end --discard-refused"),
        "{message}"
    );
}

/// Ending a session and dropping what its relay refused deletes its database and keys, and lists
/// the changes it dropped: those a plain `end` refused over (NXS-477).
#[test]
fn ending_and_dropping_the_refused_changes_deletes_the_session_and_lists_them() {
    let f = Factory::new("session-end-drop-refused");
    let refusing = TestRelay::start(Options::new()).unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    sync::set_session_relay(&f.agents, &f.coder, &url).unwrap();
    let refused = block_on(end(f.session(&f.coder), Some(Duration::from_secs(10))));
    let Err(SessionError::Refused { listed, .. }) = refused else {
        panic!("not refused: {refused:?}");
    };

    let ended = block_on(end_dropping_refused(
        f.session(&f.coder),
        Some(Duration::from_secs(10)),
    ))
    .unwrap();

    assert_eq!(ended.session, f.coder);
    assert!(!ended.dropped.is_empty(), "no dropped change listed");
    assert_eq!(ended.dropped, listed);
    let files = SessionFiles::of(&f.agents, &f.coder);
    assert!(!files.folder.exists(), "the database and keys were kept");
}

/// Dropping the refused changes never drops a change the relay neither confirmed nor refused:
/// a relay that does not answer still keeps the session (NXS-477).
#[test]
fn dropping_the_refused_changes_keeps_a_session_whose_writes_no_relay_answered() {
    let f = Factory::new("session-end-drop-unconfirmed");
    let _silent = f.silence(&f.coder);

    let refused = block_on(end_dropping_refused(
        f.session(&f.coder),
        Some(Duration::from_secs(1)),
    ));

    let Err(SessionError::NotConfirmed { unconfirmed, .. }) = &refused else {
        panic!("not refused: {refused:?}");
    };
    assert!(*unconfirmed > 0, "the leaving wrote nothing");
    let files = SessionFiles::of(&f.agents, &f.coder);
    assert!(files.database.exists(), "the database was deleted");
    assert!(files.keys.exists(), "the keys were deleted");
}

/// The id of the ad-hoc space `opened` holds where `member` is a member.
fn coder_space(opened: &Opened, member: &str) -> Option<nocentraldb::SpaceId> {
    block_on(ad_hoc::held(opened))
        .unwrap()
        .into_iter()
        .find(|space| {
            block_on(space.members().list())
                .unwrap()
                .iter()
                .any(|m| m.id.to_string() == member)
        })
        .map(|space| space.id())
}

/// The ids of the ad-hoc spaces `opened` holds.
fn ad_hoc_ids(opened: &Opened) -> Vec<nocentraldb::SpaceId> {
    block_on(ad_hoc::held(opened))
        .unwrap()
        .iter()
        .map(|space| space.id())
        .collect()
}

/// The factory's coder session, whose relay refused one change of it and then does not answer:
/// the session's later writes stay unconfirmed. The listener holds the silent relay's port.
fn refused_then_silent(f: &Factory) -> TcpListener {
    let refusing = TestRelay::start(Options::new()).unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    sync::set_session_relay(&f.agents, &f.coder, &url).unwrap();
    let opened = f.session(&f.coder);
    let first = block_on(super::held(&opened)).unwrap().remove(0);
    block_on(first.space.leave()).unwrap();
    let deadline = std::time::Instant::now() + WAIT;
    while opened.db().sync().current().refused == 0 {
        assert!(std::time::Instant::now() < deadline, "nothing was refused");
        std::thread::sleep(Duration::from_millis(50));
    }
    drop(opened);
    f.silence(&f.coder)
}

/// An end waits until the relay answered every change: one refused change already in the
/// database does not end the wait while later writes are still unconfirmed. Its refusal names
/// the refused change as well, without the advice to drop it, since this end drops them
/// (NXS-710).
#[test]
fn an_earlier_refused_change_does_not_end_the_wait_for_the_later_ones() {
    let f = Factory::new("session-end-refused-then-unconfirmed");
    let _silent = refused_then_silent(&f);

    let refused = block_on(end_dropping_refused(
        f.session(&f.coder),
        Some(Duration::from_secs(1)),
    ));

    let Err(
        e @ SessionError::NotConfirmed {
            unconfirmed,
            refused,
            ..
        },
    ) = &refused
    else {
        panic!("not refused as unconfirmed: {refused:?}");
    };
    assert!(*unconfirmed > 0, "the leaving wrote nothing");
    assert_eq!(*refused, 1, "{e}");
    let message = e.to_string();
    assert!(
        message.contains("the relay refused 1 change(s)"),
        "{message}"
    );
    assert!(!message.contains("--discard-refused"), "{message}");
    let files = SessionFiles::of(&f.agents, &f.coder);
    assert!(files.database.exists(), "the database was deleted");
}

/// A plain end that times out after a refusal says how many changes the relay refused and how
/// to drop them, since a longer timeout alone may not end the session (NXS-710).
#[test]
fn a_plain_end_that_times_out_after_a_refusal_names_the_refused_changes_and_the_way_out() {
    let f = Factory::new("session-end-plain-refused-then-unconfirmed");
    let _silent = refused_then_silent(&f);

    let refused = block_on(end(f.session(&f.coder), Some(Duration::from_secs(1))));

    let Err(e @ SessionError::NotConfirmed { refused, .. }) = &refused else {
        panic!("not refused as unconfirmed: {refused:?}");
    };
    assert_eq!(*refused, 1, "{e}");
    let message = e.to_string();
    assert!(
        message.contains("the relay refused 1 change(s)"),
        "{message}"
    );
    assert!(
        message.contains(
            "nxs session end --discard-refused drops those once the rest is confirmed or refused"
        ),
        "{message}"
    );
}

/// A wait that times out with nothing refused says nothing of refused changes (NXS-710).
#[test]
fn an_end_that_times_out_with_nothing_refused_names_no_refused_change() {
    let f = Factory::new("session-end-silent-nothing-refused");
    let _silent = f.silence(&f.coder);

    let refused = block_on(end(f.session(&f.coder), Some(Duration::from_secs(1))));

    let Err(e @ SessionError::NotConfirmed { refused, .. }) = &refused else {
        panic!("not refused as unconfirmed: {refused:?}");
    };
    assert_eq!(*refused, 0, "{e}");
    assert!(!e.to_string().contains("refused"), "{e}");
}

/// NoCentralDB, as pinned, counts a change its relay refused as refused and no longer as
/// unconfirmed (NOC-949): the count a session end waits on reaches zero with refusals (NXS-710).
#[test]
fn a_refused_change_is_not_counted_as_unconfirmed() {
    let f = Factory::new("session-refused-not-unconfirmed");
    let refusing = TestRelay::start(Options::new()).unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    sync::set_session_relay(&f.agents, &f.coder, &url).unwrap();
    let opened = f.session(&f.coder);
    let first = block_on(super::held(&opened)).unwrap().remove(0);
    block_on(first.space.leave()).unwrap();

    let deadline = std::time::Instant::now() + WAIT;
    loop {
        let sync = opened.db().sync().current();
        if sync.refused > 0 && sync.unconfirmed == 0 {
            break;
        }
        assert!(
            std::time::Instant::now() < deadline,
            "{} refused, {} unconfirmed",
            sync.refused,
            sync.unconfirmed
        );
        std::thread::sleep(Duration::from_millis(50));
    }
}

/// The end itself, handed the database while the relay may still refuse its leaving, never ends
/// the session without listing a change it drops: it refuses to end while one is unanswered, or
/// ends with each space's refused change listed (NXS-710).
#[test]
fn an_end_handed_over_before_the_relay_answered_drops_no_change_unlisted() {
    let f = Factory::new("session-end-handed-over-early");
    let refusing = TestRelay::start(Options::new()).unwrap();
    let url: RelayUrl = refusing.url().parse().unwrap();
    sync::set_session_relay(&f.agents, &f.coder, &url).unwrap();
    let opened = f.session(&f.coder);
    let left: Vec<_> = block_on(super::held(&opened))
        .unwrap()
        .into_iter()
        .map(|h| h.id)
        .collect();
    assert!(!left.is_empty(), "the session holds no space");
    let folder = opened.session_files().unwrap().folder;
    block_on(leave(&opened)).unwrap();

    let finished = block_on(super::finish(opened, &folder, super::Refusals::Drop));

    match finished {
        Err(SessionError::Unconfirmed { unconfirmed, .. }) => {
            assert!(unconfirmed > 0, "refused with nothing unconfirmed");
            assert!(folder.exists(), "the database was deleted");
        }
        Ok(dropped) => {
            for space in &left {
                assert!(
                    dropped.iter().any(|d| d.space == *space),
                    "{space} not in {dropped:?}"
                );
            }
        }
        other => panic!("neither refused as unconfirmed nor ended: {other:?}"),
    }
}

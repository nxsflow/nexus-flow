//! `Engine::session_role` (RFC 0003, "`nxs prime`", the role block): run as a session, the engine
//! reads that member's role record in the repository space and gives its role, the role file that
//! role names, the ticket the record names as `<space id>/<object id>`, and the key of that ticket
//! when the local copy holds it. The record is the only source. A device, a session without a
//! record, and a session whose record holds no role get no role block, and no error.
//!
//! With a role block, the engine reads the role file's `prime` block in the working tree: a valid
//! one is `prime`, and an invalid one, or a role file missing from the working tree, is
//! `role_file_error` with no `prime`.
//!
//! The record is the one in the ad-hoc space of the session's role (RFC 0001, "Roles in a space";
//! NXS-342, NXS-442): `Engine::member_add` creates that space for the repository's first session
//! of the role and reuses it for every later one, adds the session there as a reader and writes
//! the record there as well, and the role block reads it from there only.
//! `Engine::member_remove` removes the session from it too, and keeps the space.
//!
//! The device adds pm, pm adds its role sessions, and each syncs through NoCentralDB's in-process
//! test relay, as `crates/store/tests/sync_session_relay.rs` does, so each session holds its own
//! record.

mod common;

use std::fs;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::{block_on, options, scratch};
use nexus_flow_facade::{
    set_relay, set_session_relay, Engine, NewTicket, Options, PrimeBlock, PrimeTickets, RelayUrl,
    RoleFileErrorCode, SessionId, SessionRole,
};
use nexus_flow_store::space::init;
use nexus_flow_store::testing::ad_hoc::{ad_hoc_spaces, write_own_role, AdHocSpace};
use nexus_flow_store::testing::relay::Relay;

const WAIT: Duration = Duration::from_secs(30);

/// A repository space with a ticket the device wrote, pm added by the device, and the role
/// sessions pm added, each synced.
struct Space {
    base: PathBuf,
    url: RelayUrl,
    space: String,
    ticket_id: String,
    ticket_key: String,
    pm: SessionId,
    _relay: Relay,
}

impl Space {
    fn new(test: &str) -> Space {
        let base = scratch(test);
        let repo = base.join("repo");
        let setup = options(&base.join("data"));
        block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
        fs::create_dir_all(repo.join("factory/roles")).unwrap();
        fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        fs::write(repo.join("factory/roles/coder.md"), "# Role: coder\n").unwrap();
        let relay = block_on(Relay::allowing(&setup.data, setup.keys.clone()));
        let url: RelayUrl = relay.url().parse().unwrap();
        set_relay(&setup, &url).unwrap();

        let pm_data = || options(&base.join("pm-data"));
        let started = block_on(Engine::session_start_pairing_with(&repo, pm_data())).unwrap();
        let device = block_on(Engine::open_with(&repo, setup)).unwrap();
        let response = block_on(device.member_pair(&started.pairing_request)).unwrap();
        let pm = block_on(Engine::open_with(&repo, pm_data())).unwrap();
        let pm = block_on(pm.as_session(started.session.clone())).unwrap();
        let completed = block_on(pm.session_complete_pairing(&response)).unwrap();
        drop(pm);
        block_on(device.member_add(&completed.invitation, "pm", None, None, None)).unwrap();
        let ticket = block_on(device.ticket_create(NewTicket {
            kind: "feature".to_owned(),
            title: "The coder's ticket".to_owned(),
            description: "Written by the device".to_owned(),
            ..NewTicket::default()
        }))
        .unwrap();
        let mut device = device;
        block_on(device.sync(Some(WAIT))).unwrap();

        let space = Space {
            space: space_of(&repo),
            base,
            url,
            ticket_id: ticket.id,
            ticket_key: ticket.key,
            pm: started.session,
            _relay: relay,
        };
        space.sync(&space.pm);
        space
    }

    fn repo(&self) -> PathBuf {
        self.base.join("repo")
    }

    fn pm_data(&self) -> Options {
        options(&self.base.join("pm-data"))
    }

    /// An engine on the session `session`, in pm's data directory.
    fn session(&self, session: &SessionId) -> Engine {
        let engine = block_on(Engine::open_with(&self.repo(), self.pm_data())).unwrap();
        block_on(engine.as_session(session.clone())).unwrap()
    }

    /// Sets the relay as the session's own and waits until nothing is behind.
    fn sync(&self, session: &SessionId) {
        set_session_relay(&self.pm_data(), session, &self.url).unwrap();
        let mut engine = self.session(session);
        block_on(engine.sync(Some(WAIT))).expect("the session syncs");
    }

    /// Starts a role session, which pm adds with `role` and `ticket`, and syncs both.
    fn role_session(&self, role: &str, ticket: Option<&str>) -> SessionId {
        self.role_member(role, ticket).0
    }

    /// [`Space::role_session`], with the session's member id.
    fn role_member(&self, role: &str, ticket: Option<&str>) -> (SessionId, String) {
        let started = block_on(Engine::session_start_with(&self.repo(), self.pm_data())).unwrap();
        let pm = self.session(&self.pm);
        let added = block_on(pm.member_add(&started.invitation, role, ticket, None, None)).unwrap();
        drop(pm);
        self.sync(&self.pm);
        self.sync(&started.session);
        (started.session, added.member)
    }

    /// The ad-hoc spaces the database of `session` holds.
    fn ad_hoc(&self, session: &SessionId) -> Vec<AdHocSpace> {
        block_on(ad_hoc_spaces(&self.pm_data().data, session))
    }

    fn role_of(&self, session: &SessionId) -> Option<SessionRole> {
        block_on(self.session(session).session_role()).unwrap()
    }
}

impl Drop for Space {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

#[test]
fn a_role_session_gets_its_role_role_file_ticket_and_key_from_its_record() {
    let space = Space::new("engine-session-role");
    let ticket = format!("{}/{}", space.space, space.ticket_id);
    // A ticket the local copy does not hold: an object id no ticket has.
    let missing = format!("{}/00112233445566778899aabbccddeeff", space.space);

    let with_ticket = space.role_session("coder", Some(&ticket));
    let with_missing = space.role_session("coder", Some(&missing));

    assert_eq!(
        space.role_of(&with_ticket),
        Some(SessionRole {
            role: "coder".to_owned(),
            role_file: "factory/roles/coder.md".to_owned(),
            ticket: Some(ticket.parse().unwrap()),
            ticket_key: Some(space.ticket_key.clone()),
            prime: None,
            role_file_error: None,
        })
    );
    assert_eq!(
        space.role_of(&with_missing),
        Some(SessionRole {
            role: "coder".to_owned(),
            role_file: "factory/roles/coder.md".to_owned(),
            ticket: Some(missing.parse().unwrap()),
            ticket_key: None,
            prime: None,
            role_file_error: None,
        }),
        "the ticket stays the record's ref when the local copy does not hold it"
    );
    assert_eq!(
        space.role_of(&space.pm),
        Some(SessionRole {
            role: "pm".to_owned(),
            role_file: "factory/roles/pm.md".to_owned(),
            ticket: None,
            ticket_key: None,
            prime: None,
            role_file_error: None,
        }),
        "a record that names no ticket has neither"
    );
}

#[test]
fn a_device_and_a_session_without_a_record_get_no_role_block() {
    let base = scratch("engine-session-role-none");
    let repo = base.join("repo");
    let setup = options(&base.join("data"));
    block_on(init(&repo, &setup.data, setup.keys.clone())).unwrap();
    let started = block_on(Engine::session_start_with(&repo, setup.clone())).unwrap();
    let device = block_on(Engine::open_with(&repo, setup)).unwrap();

    assert_eq!(
        block_on(device.session_role()).unwrap(),
        None,
        "a device's role names no role file, even with the owner's record"
    );
    let session = block_on(device.as_session(started.session)).unwrap();
    assert_eq!(block_on(session.session_role()).unwrap(), None);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_role_session_gets_its_role_files_prime_block_or_the_error_reading_it() {
    let space = Space::new("engine-session-role-prime");
    let roles = space.repo().join("factory/roles");
    fs::write(
        roles.join("pm.md"),
        "---\nname: pm\nprime:\n  tickets: next\n  limit: 12\n  topics: [review, all]\n---\n\n# Role: pm\n",
    )
    .unwrap();
    fs::write(
        roles.join("coder.md"),
        "---\nprime:\n  topic: [review]\n---\n\n# Role: coder\n",
    )
    .unwrap();
    fs::write(roles.join("legal.md"), "# Role: legal\n").unwrap();
    let coder = space.role_session("coder", None);
    let legal = space.role_session("legal", None);
    fs::remove_file(roles.join("legal.md")).unwrap();

    let pm = space.role_of(&space.pm).unwrap();
    let coder = space.role_of(&coder).unwrap();
    let legal = space.role_of(&legal).unwrap();

    assert_eq!(
        pm.prime,
        Some(PrimeBlock {
            tickets: Some(PrimeTickets::Next { limit: 12 }),
            topics: vec!["review".to_owned(), "all".to_owned()],
            ..PrimeBlock::default()
        })
    );
    assert_eq!(pm.role_file_error, None);
    assert_eq!(coder.prime, None, "an invalid block is no block");
    let error = coder.role_file_error.expect("an invalid block is an error");
    assert_eq!(error.code, RoleFileErrorCode::InvalidPrimeBlock);
    assert!(
        error.message.contains("factory/roles/coder.md") && error.message.contains("prime.topic"),
        "{error:?}"
    );
    assert_eq!(legal.prime, None);
    let error = legal
        .role_file_error
        .expect("a missing role file is an error");
    assert_eq!(error.code, RoleFileErrorCode::RoleFileMissing);
    assert!(
        error.message.contains("factory/roles/legal.md"),
        "{error:?}"
    );
}

#[test]
fn a_started_session_has_exactly_one_ad_hoc_space_where_it_is_a_reader() {
    let space = Space::new("engine-session-ad-hoc");
    let (coder, member) = space.role_member("coder", None);

    let held = space.ad_hoc(&coder);

    assert_eq!(held.len(), 1, "exactly one ad-hoc space: {held:?}");
    assert_eq!(held[0].role.as_deref(), Some("reader"), "{held:?}");
    let pm_view: Vec<AdHocSpace> = space
        .ad_hoc(&space.pm)
        .into_iter()
        .filter(|s| s.space == held[0].space)
        .collect();
    assert_eq!(
        pm_view.first().and_then(|s| s.role.as_deref()),
        Some("admin"),
        "pm created it and is its admin: {pm_view:?}"
    );
    assert!(
        pm_view[0].members.contains(&(member, "reader".to_owned())),
        "{pm_view:?}"
    );
}

#[test]
fn the_role_block_comes_from_the_ad_hoc_space_never_the_repository_space() {
    let space = Space::new("engine-session-ad-hoc-source");
    let ticket = format!("{}/{}", space.space, space.ticket_id);
    let coder = space.role_session("coder", Some(&ticket));
    let repository = space.space.parse().unwrap();

    block_on(write_own_role(
        &space.pm_data().data,
        &coder,
        repository,
        "pm",
    ))
    .expect("a writer of the repository space rewrites its own record there");

    let role = space.role_of(&coder).expect("a role block");
    assert_eq!(
        role.role, "coder",
        "the record in the ad-hoc space: {role:?}"
    );
    assert_eq!(role.ticket, Some(ticket.parse().unwrap()));
    assert_eq!(role.ticket_key, Some(space.ticket_key.clone()));
}

#[test]
fn a_write_by_the_session_into_its_ad_hoc_space_is_refused() {
    let space = Space::new("engine-session-ad-hoc-write");
    let coder = space.role_session("coder", None);
    let held = space.ad_hoc(&coder);
    assert_eq!(held.len(), 1, "{held:?}");

    let refused = block_on(write_own_role(
        &space.pm_data().data,
        &coder,
        held[0].space,
        "pm",
    ))
    .expect_err("a reader writes nothing");

    assert!(refused.starts_with("NotAllowed"), "{refused}");
    assert_eq!(space.role_of(&coder).unwrap().role, "coder");
}

#[test]
fn member_remove_keeps_the_ad_hoc_space_it_empties_and_a_later_session_of_the_role_joins_it() {
    let space = Space::new("engine-session-ad-hoc-remove");
    let (coder, member) = space.role_member("coder", None);
    let ad_hoc = space.ad_hoc(&coder)[0].space;
    let pm = space.session(&space.pm);
    block_on(pm.member_remove(&member)).unwrap();
    drop(pm);
    let held = space.ad_hoc(&space.pm);
    assert!(
        held.iter().any(|s| s.space == ad_hoc),
        "the emptied ad-hoc space is gone: {held:?}"
    );

    let (later, later_member) = space.role_member("coder", None);

    let held = space.ad_hoc(&later);
    assert_eq!(held.len(), 1, "{held:?}");
    assert_eq!(
        held[0].space, ad_hoc,
        "the later session joins the same space"
    );
    assert_eq!(space.role_of(&later).unwrap().role, "coder");
    let pm_view = space.ad_hoc(&space.pm);
    let kept = pm_view.iter().find(|s| s.space == ad_hoc).unwrap();
    assert_eq!(kept.members.len(), 2, "pm and the later session: {kept:?}");
    assert!(kept.members.contains(&(later_member, "reader".to_owned())));
}

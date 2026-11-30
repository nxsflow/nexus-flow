//! Pairing pm into the account of the developer who commissions it (RFC 0001, "Starting pm"): the
//! pm session opens its member database for pairing and hands out a pairing request; a device of
//! the account pairs it as an agent and answers; pm completes the pairing with that answer and
//! then holds a certificate of the account, never its key, and the device adds it as pm. A wrong
//! answer fails and leaves pm unpaired.

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SessionId;
use nexus_flow_store::member_select::{RunAs, SessionFiles};
use nexus_flow_store::members::{self, MemberError, MemberKind};
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::session::{self, SessionError};
use nexus_flow_store::space::init;
use nocentraldb::Invitation;

/// A repository with a space `init` created, its role file for pm, and the data directories of
/// the developer's device and of pm, which runs on a machine of its own.
struct Setup {
    repo: std::path::PathBuf,
    device: DataDir,
    pm: DataDir,
}

impl Setup {
    fn new(test: &str) -> (std::path::PathBuf, Setup) {
        let base = scratch(test);
        let repo = base.join("repo");
        let device = data_dir(&base.join("data"));
        let pm = data_dir(&base.join("pm-data"));
        block_on(init(&repo, &device, keys(&device))).unwrap();
        fs::create_dir_all(repo.join("factory/roles")).unwrap();
        fs::write(repo.join("factory/roles/pm.md"), "# Role: pm\n").unwrap();
        (base, Setup { repo, device, pm })
    }

    fn device(&self) -> Opened {
        block_on(opened::repository(
            &self.repo,
            &self.device,
            keys(&self.device),
        ))
        .unwrap()
    }

    fn pm(&self, session: &SessionId) -> Opened {
        block_on(opened::repository_as(
            &self.repo,
            &self.pm,
            RunAs::Session(session.clone()),
        ))
        .unwrap()
    }
}

fn cleanup(base: &Path) {
    fs::remove_dir_all(base).unwrap();
}

#[test]
fn starting_pm_opens_a_session_for_pairing_and_prints_its_request() {
    let (base, setup) = Setup::new("pairing-start");

    let started = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();

    assert!(
        started.pairing_request.starts_with("ncdb-invite-1:"),
        "{}",
        started.pairing_request
    );
    let request: Invitation = started.pairing_request.parse().unwrap();
    assert_eq!(
        started.member.as_deref(),
        Some(request.member().to_string().as_str()),
        "pm knows its member id before it is paired (R16)"
    );
    let files = SessionFiles::of(&setup.pm, &started.session);
    assert!(files.running(), "{files:?}");
    cleanup(&base);
}

#[test]
fn a_paired_pm_is_an_agent_of_the_account_and_is_added_as_pm() {
    let (base, setup) = Setup::new("pairing-complete");
    let started = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();

    let response = block_on(members::pair(&setup.device(), &started.pairing_request)).unwrap();
    let completed = block_on(session::complete_pairing(
        &setup.pm(&started.session),
        &response,
    ))
    .unwrap();

    assert!(response.starts_with("ncdb-pair-1:"), "{response}");
    assert_eq!(completed.session, started.session);
    assert_ne!(completed.invitation, started.pairing_request);
    let device = setup.device();
    let added = block_on(members::add(
        &device,
        &completed.invitation,
        "pm",
        None,
        None,
        None,
    ))
    .unwrap();
    assert_eq!(added.kind, MemberKind::Agent);
    assert_eq!(completed.member.as_deref(), Some(added.member.as_str()));
    assert_eq!(completed.member, started.member, "pairing keeps the member");
    assert_eq!(added.role.as_deref(), Some("pm"));
    let list = block_on(members::list(&device)).unwrap();
    let owner = list.iter().find(|m| m.kind == MemberKind::Device).unwrap();
    assert_eq!(
        owner.account, added.account,
        "pm acts for the device's account"
    );
    cleanup(&base);
}

#[test]
fn a_paired_pm_holds_a_certificate_and_no_account_key() {
    let (base, setup) = Setup::new("pairing-no-key");
    let started = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();
    let response = block_on(members::pair(&setup.device(), &started.pairing_request)).unwrap();
    block_on(session::complete_pairing(
        &setup.pm(&started.session),
        &response,
    ))
    .unwrap();
    let other = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();

    let refused = block_on(members::pair(
        &setup.pm(&started.session),
        &other.pairing_request,
    ));

    assert!(
        matches!(refused, Err(MemberError::NotAllowed { .. })),
        "pm paired an agent, so it holds the account key: {refused:?}"
    );
    cleanup(&base);
}

#[test]
fn a_wrong_response_fails_and_leaves_pm_unpaired() {
    let (base, setup) = Setup::new("pairing-wrong");
    let started = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();
    let other = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();
    let theirs = block_on(members::pair(&setup.device(), &other.pairing_request)).unwrap();

    let wrong = block_on(session::complete_pairing(
        &setup.pm(&started.session),
        &theirs,
    ));
    let garbage = block_on(session::complete_pairing(
        &setup.pm(&started.session),
        "ncdb-pair-1:nothing",
    ));

    assert!(
        matches!(wrong, Err(SessionError::Pairing { .. })),
        "{wrong:?}"
    );
    assert!(
        matches!(garbage, Err(SessionError::Pairing { .. })),
        "{garbage:?}"
    );
    let refused = block_on(members::add(
        &setup.device(),
        &started.pairing_request,
        "pm",
        None,
        None,
        None,
    ));
    assert!(refused.is_err(), "an unpaired pm was added: {refused:?}");
    let ours = block_on(members::pair(&setup.device(), &started.pairing_request)).unwrap();
    assert!(
        block_on(session::complete_pairing(
            &setup.pm(&started.session),
            &ours
        ))
        .is_ok(),
        "pm no longer waits to be paired"
    );
    cleanup(&base);
}

#[test]
fn a_role_session_cannot_complete_a_pairing() {
    let (base, setup) = Setup::new("pairing-role-session");
    let pm = block_on(session::start_pairing(&setup.repo, &setup.pm)).unwrap();
    let response = block_on(members::pair(&setup.device(), &pm.pairing_request)).unwrap();
    let coder = block_on(session::start(&setup.repo, &setup.pm)).unwrap();

    let refused = block_on(session::complete_pairing(
        &setup.pm(&coder.session),
        &response,
    ));

    assert!(
        matches!(refused, Err(SessionError::NotWaiting { .. })),
        "{refused:?}"
    );
    cleanup(&base);
}

//! The repository spaces of a session's project, found or created by the browser (NXS-607; RFC
//! 0012, "A cloud session starts a project", "The browser package's calls for the one page"): a
//! browser database that is a device of the person's account finds the repository spaces of one
//! origin among those it holds, its own account's apart from a teammate's, by the origin's key;
//! and it creates the repository space under its account, with its kind marker, the origin from
//! the link and its own `owner` role record, unless the only space of that origin is a teammate's.
//! Natively, against NoCentralDB's in-process test relay, as `memory_spaces.rs`.

mod common;

use std::fs;
use std::path::Path;
use std::process::Command;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use ncdb_relay_server::local::{Options, TestRelay};
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members;
use nexus_flow_store::memory;
use nexus_flow_store::memory_repository::{self, Activity, CreateError};
use nexus_flow_store::memory_spaces;
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::origin::Origin;
use nexus_flow_store::space::init;
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::{self, NewTicket};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};
use nocentraldb::{Db, OpenOptions};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

fn identity(data: &DataDir) -> String {
    let options = OpenOptions::new(model::LOCK)
        .path(data.device())
        .key_file(data.root().join("device.keys"));
    let db = block_on(Db::open(options)).unwrap();
    db.account().identity().expect("the device has an account")
}

fn space_of(repo: &Path) -> SpaceId {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().parse().unwrap()
}

/// A checkout at `repo` whose remote `origin` is `url`.
fn checkout(repo: &Path, url: &str) {
    for args in [vec!["init", "-q"], vec!["remote", "add", "origin", url]] {
        let status = Command::new("git")
            .args(&args)
            .current_dir(repo)
            .status()
            .unwrap();
        assert!(status.success(), "git {args:?}");
    }
}

fn origin(host: &str, org: &str, repo: &str) -> Origin {
    Origin {
        host: host.to_owned(),
        org: org.to_owned(),
        repo: repo.to_owned(),
    }
}

/// A browser database in memory, with an account of its own, that a teammate's device, another
/// account, added as `developer` to the repository space of `github.com/team/project`, which holds
/// two tickets, synced until it holds that space. Gives the browser, the teammate's space and the
/// base folder.
fn browser_in_a_teammates_space(
    test: &str,
) -> (opened::Opened, SpaceId, TestRelay, std::path::PathBuf) {
    let base = scratch(test);
    let repo = base.join("repo");
    checkout(&repo, "git@github.com:team/project.git");
    let teammate = data_dir(&base.join("teammate"));
    block_on(init(&repo, &teammate, keys(&teammate))).unwrap();
    // The browser's relay URL, known once the relay runs, which must know the browser's account.
    let url = Arc::new(Mutex::new(String::new()));
    let given = Arc::clone(&url);
    let relay_of_browser = TokenRelay::new(
        move || {
            let url = given.lock().unwrap().clone();
            async move { Ok(url) }
        },
        |_identity| async { Err(RelayError::Unavailable) },
    );
    let mut browser = block_on(memory::open(relay_of_browser)).unwrap();
    let invited = block_on(memory::invitation(&browser));
    let relay = TestRelay::start(
        Options::new()
            .allow_identity(&identity(&teammate))
            .allow_identity(&account_of(&browser)),
    )
    .unwrap();
    *url.lock().unwrap() = relay.url().to_owned();
    sync::set_relay(&teammate, &relay.url().parse().unwrap()).unwrap();

    let opened = block_on(opened::repository(&repo, &teammate, keys(&teammate))).unwrap();
    for title in ["The first ticket", "The second ticket"] {
        block_on(tickets::create(
            &opened,
            NewTicket {
                kind: "feature".to_owned(),
                title: title.to_owned(),
                description: format!("{title}, for the page"),
                ..NewTicket::default()
            },
        ))
        .unwrap();
    }
    block_on(members::add(
        &opened,
        &invited.invitation,
        "developer",
        None,
        None,
        Some(&invited.fingerprint),
    ))
    .expect("the teammate adds the browser with its fingerprint");
    drop(opened);
    block_on(sync::sync(&repo, &teammate, keys(&teammate), WAIT)).unwrap();
    block_on(memory_spaces::all_caught_up(&mut browser, WAIT))
        .expect("the browser holds the space");
    (browser, space_of(&repo), relay, base)
}

fn account_of(browser: &opened::Opened) -> String {
    members::account_identity(browser).expect("the browser created its account")
}

#[test]
fn a_teammates_space_of_the_origin_is_found_as_another_accounts() {
    let (browser, theirs, _relay, base) = browser_in_a_teammates_space("memory-repository-find");

    let found = block_on(memory_repository::find(
        &browser,
        &origin("github.com", "Team", "Project"),
    ))
    .unwrap();
    assert_eq!(found.own, Vec::<SpaceId>::new());
    assert_eq!(
        found.others,
        vec![theirs],
        "compared by the origin's key, case aside"
    );

    let elsewhere = block_on(memory_repository::find(
        &browser,
        &origin("github.com", "team", "other"),
    ))
    .unwrap();
    assert!(elsewhere.own.is_empty() && elsewhere.others.is_empty());
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn no_space_is_created_beside_the_only_space_of_the_origin_a_teammate_created() {
    let (mut browser, _theirs, _relay, base) =
        browser_in_a_teammates_space("memory-repository-other");

    let refused = block_on(memory_repository::create(
        &mut browser,
        &origin("github.com", "team", "project"),
    ));
    assert!(
        matches!(refused, Err(CreateError::SpaceOfOtherAccount)),
        "{refused:?}"
    );
    assert_eq!(
        block_on(memory_spaces::listed(&browser))
            .unwrap()
            .iter()
            .filter(|l| l.kind != Some(SpaceKind::Factory))
            .count(),
        1,
        "nothing created beside the teammate's space and its factory space"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_browser_creates_the_repository_space_under_its_account_and_finds_it_as_its_own() {
    let (mut browser, _theirs, _relay, base) =
        browser_in_a_teammates_space("memory-repository-create");
    let new = origin("github.com", "NxsFlow", "Session-Project");

    let created = block_on(memory_repository::create(&mut browser, &new)).unwrap();

    let listed = block_on(memory_spaces::listed(&browser)).unwrap();
    let space = listed
        .iter()
        .find(|l| l.space == created)
        .expect("the database holds the space it created");
    assert_eq!(space.kind, Some(SpaceKind::Repository), "its kind marker");
    assert_eq!(
        space.origin,
        Some(new.clone()),
        "the origin as the link named it, case kept"
    );
    block_on(memory_spaces::read_from(&mut browser, created)).unwrap();
    let members = block_on(members::list(&browser)).unwrap();
    assert_eq!(members.len(), 1, "{members:?}");
    assert_eq!(
        members[0].role.as_deref(),
        Some("owner"),
        "its own owner record"
    );

    let found = block_on(memory_repository::find(
        &browser,
        &origin("github.com", "nxsflow", "session-project"),
    ))
    .unwrap();
    assert_eq!(found.own, vec![created]);
    assert!(found.others.is_empty());
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_found_space_tells_how_many_tickets_it_holds_and_when_one_last_changed() {
    let (mut browser, theirs, _relay, base) =
        browser_in_a_teammates_space("memory-repository-activity");
    block_on(memory_spaces::read_from(&mut browser, theirs)).unwrap();
    let read = block_on(tickets::list(&browser, Default::default())).unwrap();
    let newest = read.items.iter().filter_map(|t| t.updated_at.clone()).max();
    assert!(newest.is_some(), "the tickets carry their time");

    let activity = block_on(memory_repository::activity(&browser, theirs)).unwrap();
    assert_eq!(
        activity,
        Activity {
            tickets: 2,
            last_change: newest,
        }
    );

    let created = block_on(memory_repository::create(
        &mut browser,
        &origin("github.com", "NxsFlow", "Empty-Project"),
    ))
    .unwrap();
    let empty = block_on(memory_repository::activity(&browser, created)).unwrap();
    assert_eq!(
        empty,
        Activity {
            tickets: 0,
            last_change: None,
        },
        "a space without tickets"
    );
    drop(browser);
    fs::remove_dir_all(&base).unwrap();
}

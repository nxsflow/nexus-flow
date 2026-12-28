//! NXS-651: the account's default coordination (RFC 0014, "Where the board lives"). A person's
//! device, at the sync of a repository whose space names no coordination, finds the default among
//! the coordination spaces it holds, the one with a `coordinationDefault` record, or creates it,
//! and joins the repository to it as a join does. Of two defaults, the one created first counts,
//! ties broken by the smaller space id. A repository in a named coordination is left alone, and an
//! agent, pm included, never creates or joins the default: only a person's device does.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::config::Config;
use nexus_flow_store::coordination_default;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::requests::{self, CoordinationError};
use nexus_flow_store::space::init;
use nexus_flow_store::space_kind::SpaceKind;

struct Group {
    base: PathBuf,
    data: DataDir,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let data = data_dir(&base.join("data"));
        Group { base, data }
    }

    fn repo(&self, folder: &str) -> PathBuf {
        let repo = self.base.join(folder);
        fs::create_dir_all(&repo).unwrap();
        block_on(init(&repo, &self.data, keys(&self.data))).unwrap();
        repo
    }

    fn open(&self, repo: &Path) -> Opened {
        block_on(opened::repository(repo, &self.data, keys(&self.data))).unwrap()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn config(repo: &Path) -> Config {
    Config::read(&RepoRoot::find(repo).unwrap()).unwrap()
}

#[test]
fn a_repository_in_no_group_creates_the_default_and_joins_it() {
    let group = Group::new("default-create");
    let repo = group.repo("app");
    let mut opened = group.open(&repo);
    assert_eq!(block_on(coordination_default::find(&opened)).unwrap(), None);

    let joined = block_on(coordination_default::ensure(&mut opened))
        .unwrap()
        .expect("a repository in no group joins the default");

    let default = joined.coordination;
    assert_eq!(config(&repo).coordination, Some(default.to_string()));
    assert_eq!(opened.kind(&default), Some(SpaceKind::Coordination));
    assert_eq!(
        block_on(coordination_default::find(&opened)).unwrap(),
        Some(default)
    );
    let names: Vec<String> = block_on(requests::list(&opened))
        .unwrap()
        .into_iter()
        .map(|r| r.name)
        .collect();
    assert_eq!(names, ["app"]);
}

#[test]
fn a_second_repository_joins_the_same_default() {
    let group = Group::new("default-second");
    let first = group.repo("first");
    let second = group.repo("second");
    let default = {
        let mut opened = group.open(&first);
        block_on(coordination_default::ensure(&mut opened))
            .unwrap()
            .unwrap()
            .coordination
    };

    let mut opened = group.open(&second);
    let joined = block_on(coordination_default::ensure(&mut opened))
        .unwrap()
        .unwrap();

    assert_eq!(joined.coordination, default);
    assert_eq!(config(&second).coordination, Some(default.to_string()));
    let mut names: Vec<String> = block_on(requests::list(&opened))
        .unwrap()
        .into_iter()
        .map(|r| r.name)
        .collect();
    names.sort();
    assert_eq!(names, ["first", "second"]);
}

#[test]
fn a_repository_in_a_named_coordination_or_already_in_the_default_is_left_alone() {
    let group = Group::new("default-left-alone");
    let named = group.repo("named");
    let coordination = {
        let mut opened = group.open(&named);
        block_on(requests::create(&mut opened, Some("named")))
            .unwrap()
            .coordination
    };
    let mut opened = group.open(&named);
    assert_eq!(
        block_on(coordination_default::ensure(&mut opened)).unwrap(),
        None
    );
    assert_eq!(config(&named).coordination, Some(coordination.to_string()));
    assert_eq!(block_on(coordination_default::find(&opened)).unwrap(), None);

    let solo = group.repo("solo");
    let mut opened = group.open(&solo);
    let default = block_on(coordination_default::ensure(&mut opened))
        .unwrap()
        .unwrap()
        .coordination;
    let mut opened = group.open(&solo);
    assert_eq!(
        block_on(coordination_default::ensure(&mut opened)).unwrap(),
        None
    );
    assert_eq!(config(&solo).coordination, Some(default.to_string()));
}

#[test]
fn of_two_defaults_the_one_created_first_counts_ties_by_the_smaller_space_id() {
    let a: SpaceId = "0000000000000000000000000000000a".parse().unwrap();
    let b: SpaceId = "0000000000000000000000000000000b".parse().unwrap();
    let earlier = "2026-12-28T10:00:00Z".to_owned();
    let later = "2026-12-28T11:00:00Z".to_owned();

    assert_eq!(
        coordination_default::earliest(&[(b, earlier.clone()), (a, later.clone())]),
        Some(b)
    );
    assert_eq!(
        coordination_default::earliest(&[(b, earlier.clone()), (a, earlier.clone())]),
        Some(a)
    );
    assert_eq!(coordination_default::earliest(&[]), None);
}

#[test]
fn an_agent_never_creates_or_joins_the_default() {
    let group = Group::new("default-agent");
    let agent = data_dir(&group.base.join("agent"));
    block_on(nexus_flow_store::testing::paired_agent_data_dir(
        &group.data,
        keys(&group.data),
        &agent,
        &agent.root().join("device.keys"),
    ));
    let repo = group.base.join("pm-repo");
    fs::create_dir_all(&repo).unwrap();
    block_on(init(&repo, &agent, keys(&agent))).unwrap();
    let mut opened = block_on(opened::repository(&repo, &agent, keys(&agent))).unwrap();

    let joined = block_on(coordination_default::ensure(&mut opened)).unwrap();
    assert!(joined.is_none(), "an agent creates no default: {joined:?}");
    assert_eq!(block_on(coordination_default::find(&opened)).unwrap(), None);
    assert!(config(&repo).coordination.is_none());
}

#[test]
fn join_creates_the_default_for_a_person_s_device_and_refuses_an_agent() {
    let group = Group::new("default-join");
    let first = group.repo("first");
    let mut opened = group.open(&first);
    let joined = block_on(coordination_default::join(&mut opened, Some("first"))).unwrap();
    assert_eq!(
        block_on(coordination_default::find(&opened)).unwrap(),
        Some(joined.coordination)
    );
    assert_eq!(
        config(&first).coordination,
        Some(joined.coordination.to_string())
    );

    let agent = data_dir(&group.base.join("agent"));
    block_on(nexus_flow_store::testing::paired_agent_data_dir(
        &group.data,
        keys(&group.data),
        &agent,
        &agent.root().join("device.keys"),
    ));
    let repo = group.base.join("pm-repo");
    fs::create_dir_all(&repo).unwrap();
    block_on(init(&repo, &agent, keys(&agent))).unwrap();
    let mut pm = block_on(opened::repository(&repo, &agent, keys(&agent))).unwrap();
    let refused = block_on(coordination_default::join(&mut pm, Some("pm-repo")));
    assert!(
        matches!(refused, Err(CoordinationError::DefaultNeedsAPerson)),
        "{refused:?}"
    );
    assert!(config(&repo).coordination.is_none());
}

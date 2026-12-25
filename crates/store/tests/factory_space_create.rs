//! Every repository and coordination space gets its factory space when it is created (RFC 0013,
//! "The factory space", **Creating it.**): `nxs init` creates the repository's right after the
//! repository space, `nxs space create-coordination` the coordination's, each on the same device,
//! which is its admin and writes the `spaceFactory` record. A space created earlier gets one from
//! the first device of the account that holds it as admin (`factory::space::ensure`, run by
//! `nxs sync`).

mod common;

use std::fs;
use std::path::Path;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::{record, space as factory_space};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::members;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::requests;
use nexus_flow_store::space::{self, init};
use nexus_flow_store::space_kind::SpaceKind;

/// The factory space `opened`'s first open space names, which must be one: the device holds it,
/// it is marked a factory space, and the device is its admin with an `owner` record.
fn assert_factory_space(opened: &Opened, data: &DataDir) -> SpaceId {
    let factory = block_on(record::read(opened))
        .unwrap()
        .expect("the space names its factory space");
    let in_factory = block_on(opened::space(factory, None, data, keys(data))).unwrap();
    assert_eq!(in_factory.kind(&factory), Some(SpaceKind::Factory));
    let me = members::member_id(&in_factory);
    let record = block_on(members::record_of(&in_factory, factory, &me))
        .unwrap()
        .expect("the creating device has its record in the factory space");
    assert_eq!(record.role.as_deref(), Some("owner"));
    assert_eq!(record.access.as_deref(), Some("admin"));
    factory
}

#[test]
fn init_creates_the_repositorys_factory_space() {
    let base = scratch("factory-create-init");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();

    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();

    assert_factory_space(&opened, &data);
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn create_coordination_creates_the_coordinations_factory_space() {
    let base = scratch("factory-create-coordination");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let repository: SpaceId = block_on(init(&repo, &data, keys(&data)))
        .unwrap()
        .space
        .parse()
        .unwrap();
    let mut opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let own = block_on(record::read(&opened)).unwrap();

    let coordination = block_on(requests::create(&mut opened, Some("alpha")))
        .unwrap()
        .coordination;

    drop(opened);
    let in_coordination = block_on(opened::space(coordination, None, &data, keys(&data))).unwrap();
    let factory = assert_factory_space(&in_coordination, &data);
    assert_ne!(
        Some(factory),
        own,
        "the coordination's is a space of its own"
    );
    assert_ne!(factory, repository);
    drop(in_coordination);
    fs::remove_dir_all(&base).unwrap();
}

/// A repository space created before factory spaces existed: marked, with `nexus-flow.toml`, and
/// no `spaceFactory` record.
fn older_space(repo: &Path, data: &DataDir) -> SpaceId {
    let space = block_on(space::create(data, keys(data), SpaceKind::Repository)).unwrap();
    Config::new(&space.to_string()).write_new(repo).unwrap();
    space
}

#[test]
fn an_older_space_gets_its_factory_space_from_an_admin_device_once() {
    let base = scratch("factory-create-ensure");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    older_space(&repo, &data);
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    assert_eq!(block_on(record::read(&opened)).unwrap(), None);

    let created = block_on(factory_space::ensure(&opened)).unwrap();

    assert_eq!(created, 1);
    let factory = block_on(record::read(&opened)).unwrap().unwrap();
    assert_eq!(block_on(factory_space::ensure(&opened)).unwrap(), 0);
    assert_eq!(block_on(record::read(&opened)).unwrap(), Some(factory));
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_space_created_with_its_factory_space_gets_no_second_one() {
    let base = scratch("factory-create-ensure-init");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let factory = block_on(record::read(&opened)).unwrap();

    assert_eq!(block_on(factory_space::ensure(&opened)).unwrap(), 0);
    assert_eq!(block_on(record::read(&opened)).unwrap(), factory);
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

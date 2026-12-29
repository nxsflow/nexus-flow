//! Only a device writes its own role record (decided by the owner, NXS-451; NXS-647): an agent
//! shares its account with the account's devices, but is given its role by the member that adds
//! it. An agent of the account that a device added to the repository space without a record, as
//! NoCentralDB's own additions do, writes none for itself once it holds the space, although a
//! device of its account holds `owner` there.

mod common;

use std::fs;
use std::time::Duration;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::config::Config;
use nexus_flow_store::device_join;
use nexus_flow_store::members::{self, MemberKind};
use nexus_flow_store::model;
use nexus_flow_store::opened;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::{init, DeviceKeys};
use nexus_flow_store::sync;
use nexus_flow_store::testing;
use nexus_flow_store::testing::relay::Relay;
use nocentraldb::{AddMember, Db, OpenOptions, Role};

const WAIT: Option<Duration> = Some(Duration::from_secs(30));

#[test]
fn an_agent_of_the_account_without_a_record_writes_no_role_for_itself() {
    let base = scratch("own-records-agent");
    let repo = base.join("repo");
    let data = data_dir(&base.join("data"));
    block_on(init(&repo, &data, keys(&data))).unwrap();
    let relay = block_on(Relay::allowing(&data, keys(&data)));
    let url = relay.url().parse().unwrap();
    sync::set_relay(&data, &url).unwrap();
    let agent_data = data_dir(&base.join("agent-data"));
    let agent_keys = DeviceKeys::File(agent_data.root().join("agent.keys"));
    let DeviceKeys::File(agent_key_file) = &agent_keys else {
        unreachable!()
    };
    block_on(testing::paired_agent_data_dir(
        &data,
        keys(&data),
        &agent_data,
        agent_key_file,
    ));
    sync::set_relay(&agent_data, &url).unwrap();
    let invitation = {
        let options = OpenOptions::new(model::LOCK)
            .path(agent_data.device())
            .key_file(agent_key_file);
        block_on(block_on(Db::open(options)).unwrap().invitation())
    };
    {
        let options = OpenOptions::new(model::LOCK)
            .path(data.device())
            .key_file(data.root().join("device.keys"));
        let device = block_on(Db::open(options)).unwrap();
        let root = RepoRoot::find(&repo).unwrap();
        let id: nocentraldb::SpaceId = Config::read(&root).unwrap().repository.parse().unwrap();
        let space = block_on(device.spaces().get(id)).unwrap();
        let options = AddMember {
            role: Role::Writer,
            fingerprint: Some(invitation.fingerprint()),
        };
        block_on(space.members().add(&invitation, options)).unwrap();
    }
    block_on(sync::sync(&repo, &data, keys(&data), WAIT)).unwrap();

    let mut agent = block_on(opened::repository(&repo, &agent_data, agent_keys)).unwrap();
    block_on(sync::wait(&mut agent, WAIT)).unwrap();
    let written = block_on(device_join::write_own_records(&agent)).unwrap();

    assert_eq!(written, 0, "an agent writes no own record");
    let listed = block_on(members::list(&agent)).unwrap();
    let me = listed
        .iter()
        .find(|m| m.kind == MemberKind::Agent)
        .expect("the agent is a member");
    assert_eq!(me.role, None, "{listed:?}");
    drop(agent);
    drop(relay);
    let _ = fs::remove_dir_all(&base);
}

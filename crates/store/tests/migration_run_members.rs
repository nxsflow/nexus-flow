//! NXS-380: a run keeps every migration member it wrote through (RFC 0008, "The migration run"):
//! the one that started it, and each one a run carried on or a catch-up added. `members_of`
//! reads that list from the run, so a migration member of another run never counts as the run's,
//! even when it carries the same tag.

mod common;

use std::collections::BTreeSet;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::migration::replay::{self, RunStart};
use nexus_flow_store::migration::undo;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::init;

fn device(test: &str) -> Opened {
    let base = scratch(test);
    let data = data_dir(&base.join("data"));
    block_on(init(&base.join("repo"), &data, keys(&data))).unwrap();
    block_on(opened::repository(&base.join("repo"), &data, keys(&data))).unwrap()
}

fn start(opened: &Opened, workspace: &str, member: &str) -> String {
    block_on(replay::start_run(
        opened,
        RunStart {
            workspace: workspace.to_owned(),
            replica: "uuid ab".to_owned(),
            member: member.to_owned(),
            started_at: "2026-12-01T00:00:00Z".to_owned(),
            ops: 3,
        },
    ))
    .unwrap()
}

fn set(members: &[&str]) -> BTreeSet<String> {
    members.iter().map(|m| (*m).to_owned()).collect()
}

#[test]
fn a_run_keeps_the_member_that_started_it_and_each_one_it_was_carried_on_with() {
    let device = device("run-members-carried");
    let run = start(&device, "stream-1", "m1");
    block_on(replay::set_member(&device, &run, "m2")).unwrap();
    block_on(replay::set_member(&device, &run, "m3")).unwrap();
    // Another run in the same space, as `--from` starts one: its member is not this run's.
    start(&device, "stream-2", "m4");

    let members = block_on(undo::members_of(&device, &run)).unwrap();

    assert_eq!(members, set(&["m1", "m2", "m3"]));
}

#[test]
fn a_new_run_has_only_the_member_that_started_it() {
    let device = device("run-members-new");
    let run = start(&device, "stream-1", "m1");

    let members = block_on(undo::members_of(&device, &run)).unwrap();

    assert_eq!(members, set(&["m1"]));
}

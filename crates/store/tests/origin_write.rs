//! Only the store writes the repository's origin (RFC 0012, "The repository's origin in the
//! space", "Who writes it"): a create, an update or a delete of `spaceOrigin` through
//! `Opened::write` is refused, and the origin `init` wrote stays as it was.

mod common;

use std::fs;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened;
use nexus_flow_store::origin;
use nexus_flow_store::space::init;
use nexus_flow_store::write::WriteError;
use nocentraldb::Value;

#[test]
fn a_write_of_the_origin_through_the_write_path_is_refused() {
    let base = scratch("origin-write");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let git = |args: &[&str]| {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&repo)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}");
    };
    git(&["init", "-q"]);
    git(&[
        "remote",
        "add",
        "origin",
        "https://github.com/nxsflow/nexus-flow",
    ]);
    let report = block_on(init(&repo, &data, keys(&data))).unwrap();
    let space: SpaceId = report.space.parse().unwrap();
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
    let held = block_on(opened.find(&space, "spaceOrigin", "byCreatedAt", Vec::new())).unwrap();
    assert_eq!(held.len(), 1, "init wrote the origin");
    let id = held[0].id();

    let created = block_on(opened.write(&space, |w| {
        w.create(
            "spaceOrigin",
            [
                ("host", Value::from("evil.example")),
                ("org", Value::from("a")),
                ("repo", Value::from("b")),
                ("createdAt", Value::from("2000-01-01T00:00:00Z")),
            ],
        )
        .map(drop)
    }));
    let set = block_on(opened.write(&space, |w| {
        w.update("spaceOrigin", id, [("org", Value::from("other"))])
    }));
    let deleted = block_on(opened.write(&space, |w| w.delete("spaceOrigin", id)));

    for result in [created, set, deleted] {
        let err = result.unwrap_err();
        assert!(matches!(err, WriteError::Origin(_)), "{err:?}");
    }
    let kept = block_on(origin::read(&opened)).unwrap().unwrap();
    assert_eq!(
        (kept.host.as_str(), kept.org.as_str()),
        ("github.com", "nxsflow")
    );
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

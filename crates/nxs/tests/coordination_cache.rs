//! `nexus-flow.toml`'s `[space] coordination` is a cache of the repository space's
//! `spaceCoordination` record (RFC 0013, "The coordination join lives in the spaces"; NXS-643):
//! a command follows the record where the file names no coordination or another one, and
//! `nxs sync` rewrites the file from the record and reports `coordination_file_stale`. End to end
//! against NoCentralDB's in-process test relay.

mod common;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stdout};
use nexus_flow_facade::testing::relay::Relay;
use serde_json::Value;

/// A device whose repository `repo` syncs through a test relay, with the coordination `app` the
/// device created, and `other`, a second repository of the device with the coordination `infra`.
struct Group {
    base: PathBuf,
    repo: PathBuf,
    other: PathBuf,
    _relay: Relay,
}

impl Group {
    fn new(name: &str) -> Group {
        let base = scratch(name);
        let repo = base.join("repo");
        let other = base.join("other");
        for dir in [&repo, &other] {
            fs::create_dir_all(dir).unwrap();
        }
        ok(nxs(&base, &repo, &["init"]));
        ok(nxs(&base, &other, &["init"]));
        let setup = options(&base.join("data"));
        let relay = block_on(Relay::allowing(&setup.data, setup.keys));
        ok(nxs(
            &base,
            &repo,
            &["sync", "--relay", &relay.url(), "--timeout", "30"],
        ));
        Group {
            base,
            repo,
            other,
            _relay: relay,
        }
    }

    /// Runs `args` in `dir`, which must succeed; returns what it printed.
    fn ok(&self, dir: &Path, args: &[&str]) -> Value {
        ok(nxs(&self.base, dir, args))
    }

    /// The `nexus-flow.toml` of `dir`.
    fn file(dir: &Path) -> PathBuf {
        dir.join("nexus-flow.toml")
    }

    /// The coordination the `nexus-flow.toml` of `dir` names.
    fn named(dir: &Path) -> Option<String> {
        let text = fs::read_to_string(Group::file(dir)).unwrap();
        let value: toml::Value = text.parse().unwrap();
        value["space"]
            .get("coordination")
            .and_then(|c| c.as_str())
            .map(str::to_owned)
    }

    /// Writes `coordination` as the coordination the `nexus-flow.toml` of `dir` names, or takes
    /// the line out.
    fn name(dir: &Path, coordination: Option<&str>) {
        let file = Group::file(dir);
        let text = fs::read_to_string(&file).unwrap();
        let mut lines: Vec<String> = text
            .lines()
            .filter(|line| !line.trim_start().starts_with("coordination"))
            .map(str::to_owned)
            .collect();
        if let Some(coordination) = coordination {
            let at = lines.iter().position(|l| l.trim() == "[space]").unwrap();
            lines.insert(at + 2, format!("coordination = \"{coordination}\""));
        }
        fs::write(&file, lines.join("\n") + "\n").unwrap();
    }

    /// The names of the repositories of the coordination a command in `dir` opens.
    fn repositories(&self, dir: &Path) -> Vec<String> {
        let listed = self.ok(dir, &["repository", "list"]);
        listed
            .as_array()
            .unwrap()
            .iter()
            .map(|r| r["name"].as_str().unwrap().to_owned())
            .collect()
    }

    fn create(&self, dir: &Path, name: &str) -> String {
        let created = self.ok(dir, &["space", "create-coordination", "--name", name]);
        created["coordination"].as_str().unwrap().to_owned()
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn ok(out: nxs::Outcome) -> Value {
    assert_eq!(out.code, 0, "{}", stdout(&out));
    json(&out)
}

#[test]
fn where_file_and_record_agree_sync_leaves_the_file_and_reports_nothing() {
    let g = Group::new("coordination-cache-agree");
    let app = g.create(&g.repo, "app");
    let before = fs::read_to_string(Group::file(&g.repo)).unwrap();

    let synced = g.ok(&g.repo, &["sync", "--timeout", "30"]);

    assert_eq!(synced["coordination_file_stale"], Value::Null, "{synced}");
    assert_eq!(fs::read_to_string(Group::file(&g.repo)).unwrap(), before);
    assert_eq!(Group::named(&g.repo).as_deref(), Some(app.as_str()));
}

#[test]
fn a_file_without_the_line_follows_the_record_and_sync_writes_the_line_back() {
    let g = Group::new("coordination-cache-no-line");
    let app = g.create(&g.repo, "app");
    Group::name(&g.repo, None);

    assert_eq!(
        g.repositories(&g.repo),
        ["app"],
        "the command opens the coordination the record names"
    );
    let synced = g.ok(&g.repo, &["sync", "--timeout", "30"]);

    let stale = &synced["coordination_file_stale"];
    assert_eq!(stale["code"], "coordination_file_stale", "{synced}");
    assert_eq!(stale["file"], Value::Null, "{synced}");
    assert_eq!(stale["record"], app.as_str(), "{synced}");
    assert_eq!(stale["rewritten"], true, "{synced}");
    assert_eq!(Group::named(&g.repo).as_deref(), Some(app.as_str()));
    let again = g.ok(&g.repo, &["sync", "--timeout", "30"]);
    assert_eq!(again["coordination_file_stale"], Value::Null, "{again}");
}

#[test]
fn where_file_and_record_disagree_the_record_wins_and_sync_rewrites_the_file() {
    let g = Group::new("coordination-cache-disagree");
    let app = g.create(&g.repo, "app");
    let infra = g.create(&g.other, "infra");
    Group::name(&g.repo, Some(&infra));

    assert_eq!(
        g.repositories(&g.repo),
        ["app"],
        "the command opens the coordination the record names, not the file's"
    );
    let synced = g.ok(&g.repo, &["sync", "--timeout", "30"]);

    let stale = &synced["coordination_file_stale"];
    assert_eq!(stale["code"], "coordination_file_stale", "{synced}");
    assert_eq!(stale["file"], infra.as_str(), "{synced}");
    assert_eq!(stale["record"], app.as_str(), "{synced}");
    assert_eq!(stale["rewritten"], true, "{synced}");
    assert_eq!(Group::named(&g.repo).as_deref(), Some(app.as_str()));
}

#[test]
fn with_no_record_sync_leaves_the_file_and_reports_nothing() {
    let g = Group::new("coordination-cache-no-record");
    let before = fs::read_to_string(Group::file(&g.repo)).unwrap();

    let synced = g.ok(&g.repo, &["sync", "--timeout", "30"]);

    assert_eq!(synced["coordination_file_stale"], Value::Null, "{synced}");
    assert_eq!(fs::read_to_string(Group::file(&g.repo)).unwrap(), before);
}

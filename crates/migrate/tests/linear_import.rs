//! NXS-427: `nxs migrate --from-linear <snapshot> --tag <tag>` on a local repository space, with no
//! relay but the import's own on loopback. `--check` prints what the import would write and writes
//! nothing; the import writes it through a member of its own; a second import duplicates nothing.

mod replay_run;

use std::path::{Path, PathBuf};
use std::process::Command as Git;

use nexus_flow_migrate::linear::command::{check, import, LinearCommand};
use nexus_flow_migrate::linear::report::{ImportEntry, ImportState};
use nexus_flow_store::data_dir::{DataDir, Platform};
use nexus_flow_store::members::{self, MemberKind};
use nexus_flow_store::migration::linear::held as held_by;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{init, DeviceKeys};
use replay_run::block_on;
use serde_json::{json, Value};

/// The device's tag in every test space, so that no test's import tag is the device's.
const DEVICE_TAG: &str = "zy";

/// A git repository on `main` with its space, and the device's data directory.
struct Repo {
    root: PathBuf,
    data: DataDir,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = std::env::temp_dir().join(format!("nxs-linear-{test}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        std::fs::create_dir_all(base.join("repo")).unwrap();
        let base = base.canonicalize().unwrap();
        let root = base.join("repo");
        git(&root, &["init", "-q", "-b", "main"]);
        std::fs::write(root.join("README.md"), "repo\n").unwrap();
        git(&root, &["add", "."]);
        git(
            &root,
            &["commit", "-q", "-m", "NXS-1: the work of the first ticket"],
        );
        let path = base.join("data");
        let data = DataDir::resolve(Platform::Linux, move |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone().into_os_string())
        })
        .unwrap();
        let repo = Repo { root, data };
        block_on(init(&repo.root, &repo.data, repo.keys())).unwrap();
        repo.retag_device();
        repo
    }

    /// Gives the device [`DEVICE_TAG`]: `init` picks its tag from its random member id, and an
    /// import refuses a tag the device holds.
    fn retag_device(&self) {
        let device = self.device();
        let me = block_on(members::list(&device))
            .unwrap()
            .into_iter()
            .find(|m| m.kind == MemberKind::Device)
            .expect("the device that created the space is a member");
        block_on(members::retag(&device, &me.member, DEVICE_TAG)).unwrap();
    }

    fn keys(&self) -> DeviceKeys {
        DeviceKeys::File(self.data.root().join("device.keys"))
    }

    fn device(&self) -> Opened {
        block_on(opened::repository(&self.root, &self.data, self.keys())).unwrap()
    }

    /// The command for the snapshot `issues`, written beside the repository, and the tag `tag`.
    fn command(&self, issues: Vec<Value>, tag: &str) -> LinearCommand {
        let snapshot = self.root.parent().unwrap().join("nxs.json");
        std::fs::write(&snapshot, snapshot_text(issues)).unwrap();
        LinearCommand {
            dir: self.root.clone(),
            data: self.data.clone(),
            keys: self.keys(),
            snapshot,
            tag: tag.to_owned(),
        }
    }
}

fn git(dir: &Path, args: &[&str]) {
    let status = Git::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.org"])
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap();
    assert!(status.success(), "git {args:?}");
}

fn issue(n: u64, kind: &str) -> Value {
    json!({
        "id": format!("uuid-{n}"),
        "identifier": format!("NXS-{n}"),
        "number": n,
        "url": format!("https://linear.app/nocentraldb/issue/NXS-{n}/slug"),
        "title": format!("Ticket {n}"),
        "description": format!("Why {n}."),
        "priority": 2,
        "state": {"name": kind, "type": kind},
        "labels": [],
        "project": null,
        "parent": null,
        "assignee": null,
        "creator": "Ada Example",
        "created_at": "2026-11-01T10:00:00.000Z",
        "updated_at": "2026-11-02T10:00:00.000Z",
        "completed_at": (kind == "completed").then_some("2026-11-02T10:00:00.000Z"),
        "canceled_at": null,
        "due_date": null,
        "relations": [],
        "comments": [{"id": format!("c-{n}"), "parent": null, "author": "Ada Example",
            "created_at": "2026-11-01T11:00:00.000Z", "body": format!("Note on {n}.")}]
    })
}

fn issues() -> Vec<Value> {
    let mut two = issue(2, "backlog");
    two["relations"] = json!([{"type": "blocks", "related": "NXS-1"}]);
    vec![issue(1, "completed"), two]
}

fn snapshot_text(issues: Vec<Value>) -> String {
    json!({
        "format": "nexus-flow linear snapshot",
        "version": 1,
        "exported_at": "2026-12-12T20:00:00Z",
        "workspace": "nocentraldb",
        "team": {"key": "NXS", "name": "nexus-flow"},
        "issues": issues
    })
    .to_string()
}

fn ids() -> Vec<String> {
    vec!["NXS-1".to_owned(), "NXS-2".to_owned()]
}

#[test]
fn the_dry_run_reports_the_plan_and_writes_nothing() {
    let repo = Repo::new("check");
    let command = repo.command(issues(), "nx");

    let report = block_on(check(&command, &repo.device())).unwrap();

    assert_eq!(report.state, ImportState::Checked);
    assert_eq!(report.counts.create, 2);
    assert_eq!(report.counts.depends_on, 1);
    assert_eq!(report.counts.notes, 2);
    assert_eq!(report.counts.work["branch"], 1, "the commit names NXS-1");
    let keys: Vec<&str> = report.tickets.iter().map(|t| t.key.as_str()).collect();
    assert_eq!(keys, ["nx.1", "nx.2"]);
    let written = block_on(held_by(&repo.device(), &ids(), &[], "nx")).unwrap();
    assert!(written.tickets.is_empty(), "the dry run writes nothing");
}

#[test]
fn the_import_writes_the_plan_and_a_second_import_duplicates_nothing() {
    let repo = Repo::new("import");
    let command = repo.command(issues(), "nx");

    let report = block_on(import(&command)).unwrap();

    assert_eq!(report.state, ImportState::Imported);
    assert_eq!(report.counts.create, 2);
    let written = block_on(held_by(&repo.device(), &ids(), &[], "nx")).unwrap();
    assert_eq!(written.tickets["NXS-1"].key, "nx.1");
    assert_eq!(written.tickets["NXS-1"].fields["resolution"], "done");
    assert_eq!(
        written.tickets["NXS-1"].depends_on,
        ["NXS-2".to_owned()].into(),
        "NXS-2 blocks NXS-1"
    );
    assert_eq!(written.tickets["NXS-2"].key, "nx.2");
    assert_eq!(
        written.tickets["NXS-1"].work.len(),
        1,
        "the branch link of the commit that names it"
    );
    assert_eq!(
        written.tickets["NXS-2"].notes.len(),
        2,
        "first note and comment"
    );
    assert!(!written.tag_held, "the import member is gone");

    let again = block_on(import(&command)).unwrap();

    assert_eq!(again.counts.create, 0);
    assert_eq!(again.counts.present, 2);
    assert_eq!(again.counts.notes, 0);
    assert_eq!(again.counts.depends_on, 0);
    assert!(again.counts.work.is_empty());
    let after = block_on(held_by(&repo.device(), &ids(), &[], "nx")).unwrap();
    assert_eq!(after, written, "nothing was written twice");
}

#[test]
fn a_new_linear_ticket_and_comment_are_added_on_a_second_import() {
    let repo = Repo::new("again");
    block_on(import(&repo.command(issues(), "nx"))).unwrap();
    let mut more = issues();
    more[1]["comments"].as_array_mut().unwrap().push(
        json!({"id": "c-new", "parent": "c-2", "author": "Ada Example",
            "created_at": "2026-11-03T11:00:00.000Z", "body": "Later."}),
    );
    more[1]["title"] = json!("Renamed in Linear");
    more.push(issue(3, "started"));

    let report = block_on(import(&repo.command(more, "nx"))).unwrap();

    assert_eq!(report.counts.create, 1);
    assert_eq!(
        report.counts.notes, 2,
        "the new ticket's comment and the new one"
    );
    assert!(report.reports.contains(&ImportEntry::Diverged {
        ticket: "NXS-2".to_owned(),
        key: "nx.2".to_owned(),
        fields: vec!["title".to_owned()]
    }));
    let written = block_on(held_by(
        &repo.device(),
        &["NXS-2".to_owned(), "NXS-3".to_owned()],
        &[],
        "nx",
    ))
    .unwrap();
    assert_eq!(written.tickets["NXS-3"].key, "nx.3");
    assert_eq!(written.tickets["NXS-2"].fields["title"], "Ticket 2");
    assert_eq!(written.tickets["NXS-2"].notes.len(), 3);
}

#[test]
fn the_import_refuses_before_it_writes() {
    let repo = Repo::new("refuse");

    let bad_tag = block_on(import(&repo.command(issues(), "NX"))).unwrap_err();
    assert_eq!(bad_tag.code(), Some("not_a_tag"));

    let mut invalid = repo.command(issues(), "nx");
    std::fs::write(&invalid.snapshot, "{}").unwrap();
    let snapshot = block_on(import(&invalid)).unwrap_err();
    assert_eq!(snapshot.code(), Some("snapshot_invalid"));
    invalid.snapshot = repo.root.join("missing.json");
    assert_eq!(
        block_on(check(&invalid, &repo.device()))
            .unwrap_err()
            .code(),
        Some("snapshot_invalid")
    );

    let mut outside = repo.command(issues(), "nx");
    outside.dir = std::env::temp_dir();
    assert_eq!(
        block_on(import(&outside)).unwrap_err().code(),
        Some("no_space")
    );

    let written = block_on(held_by(&repo.device(), &ids(), &[], "nx")).unwrap();
    assert!(written.tickets.is_empty());
}

//! Reading a repository's rules from its factory space (RFC 0013, "Commands and the seam"): every
//! part with its version and its last change, one part as it stands or at an earlier version
//! rebuilt from the history, and a part's history newest first, with a gap where a change does not
//! follow the one before it and an unrecorded edit where the text no longer is the newest change's.
//! The factory space is the one the repository space's `spaceFactory` record names.

mod common;

use std::fs;
use std::path::PathBuf;

use common::{block_on, data_dir, keys, scratch};
use nexus_flow_store::config::Config;
use nexus_flow_store::data_dir::DataDir;
use nexus_flow_store::factory::read::{self, ReadError};
use nexus_flow_store::factory::{record, version};
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::opened::{self, Opened};
use nexus_flow_store::space::{self, init};
use nexus_flow_store::space_kind::SpaceKind;
use nexus_flow_store::testing::factory::{
    retire_role, write_proposal, write_role, write_text, write_unrecorded,
};

/// A repository `nxs init` made, with its factory space.
struct Repo {
    base: PathBuf,
    repo: PathBuf,
    data: DataDir,
    factory: SpaceId,
}

impl Repo {
    fn new(test: &str) -> Repo {
        let base = scratch(test);
        let repo = base.join("repo");
        let data = data_dir(&base.join("data"));
        block_on(init(&repo, &data, keys(&data))).unwrap();
        let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();
        let factory = block_on(record::read(&opened))
            .unwrap()
            .expect("init made the factory space");
        drop(opened);
        Repo {
            base,
            repo,
            data,
            factory,
        }
    }

    fn opened(&self) -> Opened {
        block_on(opened::repository(&self.repo, &self.data, keys(&self.data))).unwrap()
    }

    /// Runs `write` with the factory space open, as a device that is its admin.
    fn in_factory(&self, write: impl FnOnce(&Opened, &SpaceId)) {
        let opened = block_on(opened::space(
            self.factory,
            None,
            &self.data,
            keys(&self.data),
        ))
        .unwrap();
        write(&opened, &self.factory);
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

#[test]
fn every_part_is_listed_with_its_version_and_its_last_change() {
    let repo = Repo::new("factory-read-list");
    repo.in_factory(|o, f| {
        block_on(write_text(
            o,
            f,
            "config",
            "# Config\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_text(
            o,
            f,
            "config",
            "# Config\n\nTwo.\n",
            "2026-12-28T11:00:00Z",
        ));
        block_on(write_text(
            o,
            f,
            "factory",
            "# Factory\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_text(
            o,
            f,
            "genesis",
            "# GENESIS\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_role(
            o,
            f,
            "pm",
            "prime:\n  factory: full\n",
            "# Role: pm\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_role(
            o,
            f,
            "coder",
            "",
            "# Role: coder\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_role(
            o,
            f,
            "gone",
            "",
            "# Role: gone\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(retire_role(o, f, "gone", "2026-12-28T12:00:00Z"));
    });

    let opened = repo.opened();
    block_on(write_proposal(
        &opened,
        "ka.1",
        "config",
        "open",
        "2026-12-28T13:00:00Z",
    ));
    block_on(write_proposal(
        &opened,
        "ka.2",
        "factory",
        "declined",
        "2026-12-28T13:00:00Z",
    ));

    let parts = block_on(read::parts(&opened)).unwrap();

    let targets: Vec<&str> = parts.iter().map(|p| p.target.as_str()).collect();
    assert_eq!(
        targets,
        ["factory", "config", "genesis", "role:coder", "role:pm"],
        "the texts in their order, GENESIS, then the roles by name; no part without a text, and \
         no retired role"
    );
    assert_eq!(parts[0].open, None, "a declined proposal is not open");
    let config = &parts[1];
    assert_eq!(
        config.open.as_deref(),
        Some("ka.1"),
        "the open proposal's key"
    );
    assert_eq!(config.version, version::of_text("# Config\n\nTwo.\n"));
    assert_eq!(config.changed_at.as_deref(), Some("2026-12-28T11:00:00Z"));
    assert_eq!(
        parts[4].version,
        version::of_role("prime:\n  factory: full\n", "# Role: pm\n"),
        "a role's version covers its prime block"
    );
}

#[test]
fn a_part_is_shown_as_it_stands_or_at_an_earlier_version() {
    let repo = Repo::new("factory-read-show");
    let (one, two, three) = (
        "# Config\n\nOne.\n",
        "# Config\n\nTwo.\n",
        "# Config\n\nThree.\n",
    );
    repo.in_factory(|o, f| {
        block_on(write_text(o, f, "config", one, "2026-12-28T10:00:00Z"));
        block_on(write_text(o, f, "config", two, "2026-12-28T11:00:00Z"));
        block_on(write_text(o, f, "config", three, "2026-12-28T12:00:00Z"));
    });
    let opened = repo.opened();

    let now = block_on(read::part(&opened, "config", None)).unwrap();
    assert_eq!(now.markdown, three);
    assert_eq!(now.version, version::of_text(three));
    assert!(now.current);

    let first = block_on(read::part(&opened, "config", Some(&version::of_text(one)))).unwrap();
    assert_eq!(
        first.markdown, one,
        "rebuilt by applying the diffs backwards"
    );
    assert_eq!(first.version, version::of_text(one));
    assert!(!first.current);

    assert!(matches!(
        block_on(read::part(&opened, "config", Some("0000000000000000"))),
        Err(ReadError::VersionMissing { .. })
    ));
    assert!(matches!(
        block_on(read::part(&opened, "status-note", None)),
        Err(ReadError::PartMissing { .. })
    ));
    assert!(matches!(
        block_on(read::part(&opened, "nonsense", None)),
        Err(ReadError::TargetInvalid { .. })
    ));
}

#[test]
fn a_role_is_shown_with_its_prime_block_as_front_matter() {
    let repo = Repo::new("factory-read-role");
    repo.in_factory(|o, f| {
        block_on(write_role(
            o,
            f,
            "pm",
            "prime:\n  factory: full\n",
            "# Role: pm\n",
            "2026-12-28T10:00:00Z",
        ));
    });

    let shown = block_on(read::part(&repo.opened(), "role:pm", None)).unwrap();

    assert_eq!(
        shown.markdown,
        "---\nprime:\n  factory: full\n---\n\n# Role: pm\n"
    );
    assert_eq!(
        shown.version,
        version::of_role("prime:\n  factory: full\n", "# Role: pm\n")
    );
}

#[test]
fn the_history_is_newest_first_with_its_gaps() {
    let repo = Repo::new("factory-read-history");
    let (one, two, three) = (
        "# Config\n\nOne.\n",
        "# Config\n\nTwo.\n",
        "# Config\n\nThree.\n",
    );
    repo.in_factory(|o, f| {
        block_on(write_text(o, f, "config", one, "2026-12-28T10:00:00Z"));
        block_on(write_unrecorded(o, f, "config", two));
    });
    let history = block_on(read::history(&repo.opened(), "config")).unwrap();
    assert_eq!(history.changes.len(), 1);
    assert!(
        history.unrecorded,
        "the text is no longer the newest change's version"
    );
    assert!(
        matches!(
            block_on(read::part(
                &repo.opened(),
                "config",
                Some(&version::of_text(one))
            )),
            Err(ReadError::HistoryBroken { .. })
        ),
        "an earlier version is not rebuilt across an unrecorded edit"
    );

    repo.in_factory(|o, f| {
        block_on(write_text(o, f, "config", three, "2026-12-28T12:00:00Z"));
    });
    let history = block_on(read::history(&repo.opened(), "config")).unwrap();

    assert!(!history.unrecorded);
    assert_eq!(history.version, version::of_text(three));
    let versions: Vec<&str> = history.changes.iter().map(|c| c.version.as_str()).collect();
    assert_eq!(
        versions,
        [version::of_text(three), version::of_text(one)],
        "newest first"
    );
    assert!(
        history.changes[0].gap,
        "its previous is the unrecorded version, not the change before it"
    );
    assert_eq!(history.changes[1].previous, None, "the first text has none");
    assert!(!history.changes[1].gap);
    assert_eq!(history.changes[0].at, "2026-12-28T12:00:00Z");
    assert!(history.changes[0].diff.contains("+Three."));
    assert_eq!(
        block_on(read::part(
            &repo.opened(),
            "config",
            Some(&version::of_text(two))
        ))
        .unwrap()
        .markdown,
        two,
        "the version an unrecorded edit left is rebuilt from the change after it"
    );
}

#[test]
fn a_space_without_a_factory_space_reads_as_missing() {
    let base = scratch("factory-read-missing");
    let data = data_dir(&base.join("data"));
    let repo = base.join("repo");
    let older = block_on(space::create(&data, keys(&data), SpaceKind::Repository)).unwrap();
    Config::new(older.to_string()).write_new(&repo).unwrap();
    let opened = block_on(opened::repository(&repo, &data, keys(&data))).unwrap();

    assert!(matches!(
        block_on(read::parts(&opened)),
        Err(ReadError::SpaceMissing)
    ));
    assert_eq!(ReadError::SpaceMissing.code(), "factory_space_missing");
    drop(opened);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn every_part_with_the_retired_roles_is_listed_in_the_browser_s_order() {
    let repo = Repo::new("factory-read-all");
    repo.in_factory(|o, f| {
        block_on(write_text(
            o,
            f,
            "status-note",
            "# Status\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_text(
            o,
            f,
            "config",
            "# Config\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_text(
            o,
            f,
            "genesis",
            "# Genesis\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_role(
            o,
            f,
            "coder",
            "",
            "# Role: coder\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(write_role(
            o,
            f,
            "gone",
            "",
            "# Role: gone\n",
            "2026-12-28T10:00:00Z",
        ));
        block_on(retire_role(o, f, "gone", "2026-12-28T12:00:00Z"));
    });
    let opened = repo.opened();
    block_on(write_proposal(
        &opened,
        "ka.2",
        "config",
        "open",
        "2026-12-28T14:00:00Z",
    ));
    block_on(write_proposal(
        &opened,
        "ka.1",
        "config",
        "open",
        "2026-12-28T13:00:00Z",
    ));

    let parts = block_on(read::parts_with_retired(&opened)).unwrap();

    let targets: Vec<(&str, bool)> = parts
        .iter()
        .map(|p| (p.target.as_str(), p.retired))
        .collect();
    assert_eq!(
        targets,
        [
            ("config", false),
            ("genesis", false),
            ("status-note", false),
            ("role:coder", false),
            ("role:gone", true),
        ],
        "the texts with GENESIS after CONFIG, then every role by name, the retired ones marked"
    );
    assert_eq!(
        parts[0].proposals,
        ["ka.1", "ka.2"],
        "every open proposal, oldest first"
    );
    assert_eq!(parts[0].open.as_deref(), Some("ka.1"));
    assert_eq!(parts[0].changed_why.as_deref(), Some("A rule of the test."));
    assert_eq!(parts[0].changed_source.as_deref(), Some("person"));
    assert_eq!(parts[4].changed_at.as_deref(), Some("2026-12-28T12:00:00Z"));
    let listed: Vec<String> = block_on(read::parts(&opened))
        .unwrap()
        .into_iter()
        .map(|p| p.target)
        .collect();
    assert_eq!(
        listed,
        ["config", "genesis", "status-note", "role:coder"],
        "nxs factory list leaves the retired roles out, in the same order"
    );
}

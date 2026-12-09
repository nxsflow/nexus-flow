use super::*;
use std::fs;
use std::process::Command;

use clap::Parser;

/// A throwaway repository; every commit and tag is made through git itself.
struct Repo {
    dir: tempfile::TempDir,
}

impl Repo {
    fn new() -> Self {
        let repo = Repo {
            dir: tempfile::tempdir().unwrap(),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write("changes/README.md", "# not a fragment\n");
        repo.commit("start");
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn git(&self, args: &[&str]) {
        let out = Command::new("git")
            .current_dir(self.root())
            .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
            .args(["-c", "commit.gpgsign=false", "-c", "tag.gpgsign=false"])
            .args(args)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "git {args:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn read(&self, path: &str) -> String {
        fs::read_to_string(self.root().join(path)).unwrap()
    }

    /// A fragment whose sections hold `<Section> of <slug>.`
    fn fragment(&self, slug: &str, kind: &str, introduced: Option<&str>, summary: &str) {
        let sections: &[&str] = match kind {
            "feature" => &["Problem", "Use"],
            "breaking" => &["Problem", "Use", "Migration"],
            "fix" => &["Symptom", "When", "Cause", "Fix"],
            _ => &[],
        };
        let body: String = sections
            .iter()
            .map(|s| format!("\n## {s}\n{s} of {slug}.\n"))
            .collect();
        let introduced = introduced
            .map(|v| format!("introduced: {v}\n"))
            .unwrap_or_default();
        self.write(
            &format!("changes/{slug}.md"),
            &format!("---\ntype: {kind}\ntickets: [NXS-359]\n{introduced}---\n{summary}\n{body}"),
        );
    }

    fn index(&self, releases: &[&str]) {
        let entries: Vec<String> = releases
            .iter()
            .map(|v| {
                let stage = if v.contains("-beta.") { "beta" } else { "release" };
                format!(
                    "{{\"version\": \"{v}\", \"stage\": \"{stage}\", \"tag\": \"v{v}\", \"date\": \"2027-01-11\"}}"
                )
            })
            .collect();
        self.write(
            "release-notes/index.json",
            &format!("{{\"releases\": [{}]}}\n", entries.join(", ")),
        );
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    fn tag(&self, tag: &str) {
        self.git(&["tag", tag]);
    }

    fn draft(&self, version: &str, stable: bool) -> Result<Drafted> {
        draft(
            self.root(),
            &Args {
                version: version.into(),
                stable,
                head: "HEAD".into(),
                dir: "release-notes".into(),
            },
        )
    }
}

#[test]
fn the_first_beta_gets_the_skeleton_in_the_owners_order() {
    let repo = Repo::new();
    repo.fragment(
        "a-thing-to-try",
        "feature",
        None,
        "You can try a thing.\nIt is new.",
    );
    repo.fragment(
        "breaking-the-old-flag",
        "breaking",
        None,
        "The old flag goes.",
    );
    repo.fragment("c-old-bug", "fix", Some("0.225.0"), "An old bug is gone.");
    repo.fragment("d-cycle-bug", "fix", Some("cycle"), "A cycle bug is gone.");
    repo.fragment("e-internal", "internal", None, "Nobody sees this.");
    repo.fragment(
        "f-legacy",
        "deprecation",
        None,
        "`--legacy` is deprecated; use `--new`.",
    );
    repo.fragment(
        "g-advisory",
        "security",
        None,
        "A dependency with an advisory is upgraded.",
    );
    repo.commit("fragments");

    let drafted = repo.draft("0.700.0", false).unwrap();
    assert_eq!(drafted.path, PathBuf::from("release-notes/0.700.0.md"));
    assert!(drafted.summary.contains("0.700.0-beta.1"), "{drafted:?}");
    assert_eq!(
        repo.read("release-notes/0.700.0.md"),
        "## New in this version

- You can try a thing. It is new.
- The old flag goes.
- `--legacy` is deprecated; use `--new`.

## A thing to try

You can try a thing.
It is new.

Problem of a-thing-to-try.

Use of a-thing-to-try.

## Breaking the old flag

The old flag goes.

Problem of breaking-the-old-flag.

Use of breaking-the-old-flag.

**Migration.** Migration of breaking-the-old-flag.

## Fixed bugs

- An old bug is gone.
- A dependency with an advisory is upgraded.

## Known issues

- None known.
"
    );
}

#[test]
fn a_stable_lists_only_the_bugs_a_stable_carried() {
    let repo = Repo::new();
    repo.index(&["0.700.0-beta.1", "0.700.0", "0.701.0-beta.1"]);
    repo.fragment("a-v1-bug", "fix", Some("0.225.0"), "A v1 bug is gone.");
    repo.fragment(
        "b-stable-bug",
        "fix",
        Some("0.700.0"),
        "A bug of 0.700.0 is gone.",
    );
    repo.fragment(
        "c-old-beta-bug",
        "fix",
        Some("0.700.0-beta.1"),
        "A bug of the 0.700 line is gone.",
    );
    repo.fragment(
        "d-new-beta-bug",
        "fix",
        Some("0.701.0-beta.1"),
        "A bug only a beta had is gone.",
    );
    repo.fragment("e-cycle-bug", "fix", Some("cycle"), "A cycle bug is gone.");
    repo.commit("fixes");

    repo.draft("0.701.0", true).unwrap();
    let notes = repo.read("release-notes/0.701.0.md");
    assert!(
        notes.contains(
            "## Fixed bugs

- A v1 bug is gone.
- A bug of 0.700.0 is gone.
- A bug of the 0.700 line is gone.

## Known issues"
        ),
        "{notes}"
    );
    assert!(!notes.contains("Changes since beta"), "{notes}");
}

#[test]
fn a_beta_lists_every_bug_a_release_carried() {
    let repo = Repo::new();
    repo.index(&["0.700.0-beta.1", "0.700.0", "0.701.0-beta.1"]);
    repo.fragment(
        "a-stable-bug",
        "fix",
        Some("0.700.0"),
        "A bug of 0.700.0 is gone.",
    );
    repo.fragment(
        "b-beta-bug",
        "fix",
        Some("0.701.0-beta.1"),
        "A bug of the last beta is gone.",
    );
    repo.fragment("c-cycle-bug", "fix", Some("cycle"), "A cycle bug is gone.");
    repo.commit("fixes");

    repo.draft("0.702.0", false).unwrap();
    let notes = repo.read("release-notes/0.702.0.md");
    assert!(
        notes.contains(
            "## Fixed bugs

- A bug of 0.700.0 is gone.
- A bug of the last beta is gone.

## Known issues"
        ),
        "{notes}"
    );
}

#[test]
fn an_empty_list_says_none() {
    let repo = Repo::new();
    repo.fragment("a-internal", "internal", None, "Nobody sees this.");
    repo.commit("internal only");

    repo.draft("0.700.0", false).unwrap();
    assert_eq!(
        repo.read("release-notes/0.700.0.md"),
        "## New in this version

- None.

## Fixed bugs

- None.

## Known issues

- None known.
"
    );
}

#[test]
fn a_later_beta_keeps_the_curated_notes_and_gets_the_changes_since_the_beta_before() {
    let repo = Repo::new();
    repo.fragment("a-feature", "feature", None, "A first feature.");
    repo.commit("beta 1");
    repo.tag("v0.700.0-beta.1");
    let curated = "## New in this version\n\n- Curated.\n\n## Known issues\n\n- None known.\n";
    repo.write("release-notes/0.700.0.md", curated);
    repo.fragment("b-feature", "feature", None, "A second feature.");
    repo.fragment(
        "c-fix",
        "fix",
        Some("0.700.0-beta.1"),
        "A beta 1 bug is gone.",
    );
    repo.fragment("d-internal", "internal", None, "Nobody sees this.");
    repo.commit("after beta 1");

    let drafted = repo.draft("0.700.0", false).unwrap();
    assert!(drafted.summary.contains("0.700.0-beta.2"), "{drafted:?}");
    assert_eq!(
        repo.read("release-notes/0.700.0.md"),
        format!(
            "{curated}\n## Changes since beta 1\n\n- A second feature.\n- A beta 1 bug is gone.\n"
        )
    );

    repo.tag("v0.700.0-beta.2");
    repo.fragment("e-feature", "feature", None, "A third feature.");
    repo.commit("after beta 2");
    repo.draft("0.700.0", false).unwrap();
    assert_eq!(
        repo.read("release-notes/0.700.0.md"),
        format!("{curated}\n## Changes since beta 2\n\n- A third feature.\n")
    );
}

#[test]
fn the_first_beta_refuses_to_overwrite_notes_that_exist() {
    let repo = Repo::new();
    repo.fragment("a-feature", "feature", None, "A feature.");
    repo.commit("fragments");
    repo.write("release-notes/0.700.0.md", "Curated.\n");

    let err = format!("{:#}", repo.draft("0.700.0", false).unwrap_err());
    assert!(err.contains("release-notes/0.700.0.md"), "{err}");
    assert_eq!(repo.read("release-notes/0.700.0.md"), "Curated.\n");
}

#[test]
fn a_stable_over_the_beta_notes_redrafts_the_fixed_bugs_and_drops_the_changes_since_beta() {
    let repo = Repo::new();
    repo.index(&["0.700.0-beta.1", "0.700.0"]);
    repo.fragment(
        "a-stable-bug",
        "fix",
        Some("0.700.0"),
        "A stable bug is gone.",
    );
    repo.fragment(
        "b-beta-bug",
        "fix",
        Some("0.701.0-beta.1"),
        "A beta bug is gone.",
    );
    repo.commit("fixes");
    repo.write(
        "release-notes/0.701.0.md",
        "## New in this version\n\n- Curated.\n\n## Fixed bugs\n\n- Curated fix.\n\n## Known issues\n\n- Curated issue.\n\n## Changes since beta 1\n\n- Something.\n",
    );

    let drafted = repo.draft("0.701.0", true).unwrap();
    assert!(drafted.summary.contains("stable"), "{drafted:?}");
    assert_eq!(
        repo.read("release-notes/0.701.0.md"),
        "## New in this version\n\n- Curated.\n\n## Fixed bugs\n\n- A stable bug is gone.\n\n## Known issues\n\n- Curated issue.\n"
    );
}

#[test]
fn a_version_that_is_not_plain_is_refused() {
    let repo = Repo::new();
    for version in ["0.700.0-beta.1", "0.700", "v0.700.0"] {
        let err = format!("{:#}", repo.draft(version, false).unwrap_err());
        assert!(err.contains(version), "{version}: {err}");
    }
}

#[test]
fn a_malformed_fragment_is_refused_with_its_path() {
    let repo = Repo::new();
    repo.write("changes/broken.md", "no frontmatter\n");
    repo.commit("broken");
    let err = format!("{:#}", repo.draft("0.700.0", false).unwrap_err());
    assert!(err.contains("changes/broken.md"), "{err}");
}

#[test]
fn the_command_takes_its_arguments() {
    let cli = crate::Cli::try_parse_from(["xtask", "draft-notes", "0.700.0"]).unwrap();
    match cli.command {
        crate::Command::DraftNotes(args) => {
            assert_eq!(args.version, "0.700.0");
            assert!(!args.stable);
            assert_eq!(
                (args.head.as_str(), args.dir.as_str()),
                ("HEAD", "release-notes")
            );
        }
        other => panic!("parsed as {other:?}"),
    }
    let cli = crate::Cli::try_parse_from(["xtask", "draft-notes", "0.700.0", "--stable"]).unwrap();
    match cli.command {
        crate::Command::DraftNotes(args) => assert!(args.stable),
        other => panic!("parsed as {other:?}"),
    }
}

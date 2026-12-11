use super::*;
use std::fs;
use std::process::Command;

/// A throwaway repository; every commit and tag is made through git itself.
struct Repo {
    dir: tempfile::TempDir,
}

impl Repo {
    fn new(workspace_version: &str) -> Self {
        let repo = Repo {
            dir: tempfile::tempdir().unwrap(),
        };
        repo.git(&["init", "-q", "-b", "main"]);
        repo.write(
            "Cargo.toml",
            &format!("[workspace]\nmembers = []\n\n[workspace.package]\nversion = \"{workspace_version}\"\n"),
        );
        repo.write("changes/README.md", "# not a fragment\n");
        repo.commit("start");
        repo
    }

    fn root(&self) -> &Path {
        self.dir.path()
    }

    fn git(&self, args: &[&str]) -> String {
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
        String::from_utf8_lossy(&out.stdout).into_owned()
    }

    fn write(&self, path: &str, text: &str) {
        let path = self.root().join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn fragment(&self, slug: &str, kind: &str) {
        let body = match kind {
            "feature" => "## Problem\nP.\n\n## Use\nU.\n",
            "breaking" => "## Problem\nP.\n\n## Use\nU.\n\n## Migration\nM.\n",
            "fix" => "## Symptom\nS.\n\n## When\nW.\n\n## Cause\nC.\n\n## Fix\nF.\n",
            _ => "",
        };
        let introduced = if kind == "fix" {
            "introduced: cycle\n"
        } else {
            ""
        };
        self.write(
            &format!("changes/{slug}.md"),
            &format!(
                "---\ntype: {kind}\ntickets: [NXS-356]\n{introduced}---\nA summary.\n\n{body}"
            ),
        );
    }

    fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "--allow-empty", "-m", message]);
    }

    fn tag(&self, tag: &str) {
        self.git(&["tag", tag]);
    }

    fn next(&self, stage: Stage) -> Result<Answer> {
        self.next_at(stage, "HEAD")
    }

    fn notes(&self) -> Result<String> {
        notes(
            self.root(),
            &Opts {
                stage: Stage::Alpha,
                head: "HEAD".into(),
                index: "release-notes/index.json".into(),
                dry_run: false,
            },
        )
    }

    /// What a dry run of alpha.yml computes (NXS-429): the next alpha and its notes, never skipped.
    fn dry_run(&self) -> (Result<Answer>, Result<String>) {
        let opts = Opts {
            stage: Stage::Alpha,
            head: "HEAD".into(),
            index: "release-notes/index.json".into(),
            dry_run: true,
        };
        (compute(self.root(), &opts), notes(self.root(), &opts))
    }

    fn next_at(&self, stage: Stage, head: &str) -> Result<Answer> {
        compute(
            self.root(),
            &Opts {
                stage,
                head: head.into(),
                index: "release-notes/index.json".into(),
                dry_run: false,
            },
        )
    }
}

fn index(releases: &[(&str, &str)]) -> String {
    let entries: Vec<String> = releases
        .iter()
        .map(|(v, s)| format!("{{\"version\": \"{v}\", \"stage\": \"{s}\", \"tag\": \"v{v}\", \"date\": \"2026-12-08\"}}"))
        .collect();
    format!("{{\"releases\": [{}]}}\n", entries.join(", "))
}

#[test]
fn the_first_alpha_is_the_workspace_version_alpha_1_with_every_fragment() {
    let repo = Repo::new("0.700.0");
    repo.fragment("b-feature", "feature");
    repo.fragment("a-internal", "internal");
    repo.commit("two fragments");

    let answer = repo.next(Stage::Alpha).unwrap();
    assert_eq!(
        answer,
        Answer {
            skip: false,
            reason: None,
            real_alpha_skip: None,
            target: Some("0.700.0".into()),
            n: Some(1),
            version: Some("0.700.0-alpha.1".into()),
            tag: Some("v0.700.0-alpha.1".into()),
            previous: None,
            last_release: None,
            fragments: vec![
                "changes/a-internal.md".into(),
                "changes/b-feature.md".into()
            ],
        }
    );
}

#[test]
fn without_a_last_release_the_fragment_types_do_not_raise_the_target() {
    let repo = Repo::new("0.700.0");
    repo.fragment("break", "breaking");
    repo.commit("a break");
    assert_eq!(
        repo.next(Stage::Alpha).unwrap().tag.unwrap(),
        "v0.700.0-alpha.1"
    );
}

#[test]
fn the_next_alpha_counts_up_from_the_highest_alpha_tag_of_the_target() {
    let repo = Repo::new("0.700.0");
    repo.fragment("one", "fix");
    repo.commit("one");
    repo.tag("v0.700.0-alpha.1");
    // A tag on another branch counts for N, though it is not the previous alpha.
    repo.git(&["checkout", "-q", "-b", "side"]);
    repo.commit("side");
    repo.tag("v0.700.0-alpha.4");
    repo.git(&["checkout", "-q", "main"]);
    // Another target's tags do not count.
    repo.tag("v0.699.0-alpha.9");
    repo.fragment("two", "feature");
    repo.commit("two");

    let answer = repo.next(Stage::Alpha).unwrap();
    assert_eq!(answer.tag.as_deref(), Some("v0.700.0-alpha.5"));
    assert_eq!(answer.n, Some(5));
    assert_eq!(answer.previous.as_deref(), Some("v0.699.0-alpha.9"));
    assert_eq!(answer.fragments, vec!["changes/two.md".to_string()]);
}

#[test]
fn an_alpha_with_only_internal_fragments_since_the_previous_is_skipped() {
    let repo = Repo::new("0.700.0");
    repo.fragment("one", "feature");
    repo.commit("one");
    repo.tag("v0.700.0-alpha.1");
    repo.fragment("two", "internal");
    repo.commit("two");

    let answer = repo.next(Stage::Alpha).unwrap();
    assert!(answer.skip);
    assert_eq!(answer.tag, None);
    assert_eq!(answer.previous.as_deref(), Some("v0.700.0-alpha.1"));
    assert!(
        answer
            .reason
            .as_deref()
            .unwrap()
            .contains("v0.700.0-alpha.1"),
        "{answer:?}"
    );

    // No fragment at all since the previous alpha skips too.
    repo.commit("nothing");
    repo.git(&["tag", "-d", "v0.700.0-alpha.1"]);
    repo.git(&["tag", "v0.700.0-alpha.1", "HEAD"]);
    assert!(repo.next(Stage::Alpha).unwrap().skip);
}

#[test]
fn no_fragment_at_all_skips_the_first_alpha() {
    let repo = Repo::new("0.700.0");
    let answer = repo.next(Stage::Alpha).unwrap();
    assert!(answer.skip);
    assert!(answer.fragments.is_empty());
}

#[test]
fn the_last_release_bumped_for_the_fragments_raises_the_target_above_the_workspace() {
    let repo = Repo::new("0.700.0");
    repo.write(
        "release-notes/index.json",
        &index(&[
            ("0.700.0", "beta"),
            ("0.700.0", "release"),
            ("0.699.0", "release"),
            ("0.701.0", "beta"),
        ]),
    );
    repo.fragment("fix", "fix");
    repo.commit("a fix after 0.700.0");
    let answer = repo.next(Stage::Alpha).unwrap();
    assert_eq!(answer.last_release.as_deref(), Some("0.700.0"));
    assert_eq!(answer.tag.as_deref(), Some("v0.700.1-alpha.1"));

    repo.fragment("feature", "feature");
    repo.commit("a feature");
    assert_eq!(
        repo.next(Stage::Alpha).unwrap().tag.unwrap(),
        "v0.701.0-alpha.1"
    );
}

#[test]
fn the_workspace_version_wins_when_it_is_higher() {
    let repo = Repo::new("0.701.0");
    repo.write(
        "release-notes/index.json",
        &index(&[("0.700.0", "release")]),
    );
    repo.fragment("fix", "fix");
    repo.commit("after the cut, main says 0.701.0");
    assert_eq!(
        repo.next(Stage::Alpha).unwrap().tag.unwrap(),
        "v0.701.0-alpha.1"
    );
}

#[test]
fn a_beta_counts_its_own_tags_and_is_never_skipped() {
    let repo = Repo::new("0.700.0");
    repo.fragment("only", "internal");
    repo.commit("internal only");
    repo.tag("v0.700.0-alpha.7");
    repo.tag("v0.700.0-beta.1");
    repo.commit("a cherry-pick");

    let answer = repo.next(Stage::Beta).unwrap();
    assert!(!answer.skip);
    assert_eq!(answer.tag.as_deref(), Some("v0.700.0-beta.2"));
    assert_eq!(answer.previous.as_deref(), Some("v0.700.0-beta.1"));
}

#[test]
fn it_reads_the_head_not_the_working_tree() {
    let repo = Repo::new("0.700.0");
    repo.fragment("one", "feature");
    repo.commit("one");
    let first = repo.git(&["rev-parse", "HEAD"]);
    repo.fragment("two", "feature");
    repo.commit("two");
    // A broken fragment and another version in the working tree change nothing.
    repo.write("changes/broken.md", "no frontmatter\n");
    repo.write("Cargo.toml", "[workspace.package]\nversion = \"9.9.9\"\n");

    let answer = repo.next_at(Stage::Alpha, first.trim()).unwrap();
    assert_eq!(answer.fragments, vec!["changes/one.md".to_string()]);
    assert_eq!(answer.tag.as_deref(), Some("v0.700.0-alpha.1"));
    assert_eq!(repo.next(Stage::Alpha).unwrap().fragments.len(), 2);
}

#[test]
fn a_malformed_fragment_version_or_index_is_an_error_naming_the_file() {
    let repo = Repo::new("0.700.0");
    repo.write("changes/broken.md", "no frontmatter\n");
    repo.commit("broken");
    let err = format!("{:#}", repo.next(Stage::Alpha).unwrap_err());
    assert!(err.contains("changes/broken.md"), "{err}");

    let repo = Repo::new("0.700.0-alpha.1");
    let err = format!("{:#}", repo.next(Stage::Alpha).unwrap_err());
    assert!(err.contains("Cargo.toml"), "{err}");

    let repo = Repo::new("0.700.0");
    repo.write(
        "release-notes/index.json",
        "{\"releases\": [{\"version\": \"0.7\", \"stage\": \"release\"}]}",
    );
    repo.commit("bad index");
    let err = format!("{:#}", repo.next(Stage::Alpha).unwrap_err());
    assert!(err.contains("release-notes/index.json"), "{err}");

    let err = format!(
        "{:#}",
        repo.next_at(Stage::Alpha, "no-such-ref").unwrap_err()
    );
    assert!(err.contains("no-such-ref"), "{err}");
}

#[test]
fn the_notes_of_an_alpha_hold_its_fragments_as_they_stand_at_the_head() {
    let repo = Repo::new("0.700.0");
    repo.fragment("old", "feature");
    repo.commit("old");
    repo.tag("v0.700.0-alpha.1");
    repo.fragment("new-fix", "fix");
    repo.fragment("new-internal", "internal");
    repo.commit("new");
    let head = repo.git(&["rev-parse", "HEAD"]);
    // The working tree changes nothing.
    repo.write("changes/new-fix.md", "no frontmatter\n");

    let notes = notes(
        repo.root(),
        &Opts {
            stage: Stage::Alpha,
            head: head.trim().into(),
            index: "release-notes/index.json".into(),
            dry_run: false,
        },
    )
    .unwrap();

    assert!(
        notes.starts_with("Alpha, not on any update channel. Previous alpha: v0.700.0-alpha.1.\n"),
        "{notes}"
    );
    assert!(
        notes.contains("## Fixes\n\n### NXS-356\n\nA summary.\n"),
        "{notes}"
    );
    assert!(!notes.contains("## Features"), "{notes}");
}

#[test]
fn an_alpha_that_is_skipped_has_no_notes() {
    let repo = Repo::new("0.700.0");
    repo.fragment("plumbing", "internal");
    repo.commit("internal only");
    let err = format!("{:#}", repo.notes().unwrap_err());
    assert!(err.contains("no alpha follows"), "{err}");
    assert!(err.contains("no fragment other than internal"), "{err}");
}

#[test]
fn a_beta_has_no_raw_notes() {
    let repo = Repo::new("0.700.0");
    repo.fragment("f", "feature");
    repo.commit("f");
    let err = format!(
        "{:#}",
        notes(
            repo.root(),
            &Opts {
                stage: Stage::Beta,
                head: "HEAD".into(),
                index: "release-notes/index.json".into(),
                dry_run: false,
            },
        )
        .unwrap_err()
    );
    assert!(err.contains("only an alpha"), "{err}");
}

/// NXS-429: a dry run of alpha.yml builds, signs and self-verifies an alpha even where a real alpha
/// of the head would be skipped, so it proves the pipeline on any commit. The answer says why a real
/// alpha would be skipped, and the notes are rendered from whatever fragments there are.
#[test]
fn a_dry_run_is_never_skipped_and_says_why_a_real_alpha_would_be() {
    let repo = Repo::new("0.700.0");
    repo.fragment("one", "feature");
    repo.commit("one");
    repo.tag("v0.700.0-alpha.5");
    repo.fragment("two", "internal");
    repo.commit("two");
    assert!(
        repo.next(Stage::Alpha).unwrap().skip,
        "a real alpha is skipped"
    );

    let (answer, notes) = repo.dry_run();
    let answer = answer.unwrap();
    assert!(!answer.skip, "{answer:?}");
    assert_eq!(answer.version.as_deref(), Some("0.700.0-alpha.6"));
    assert_eq!(answer.tag.as_deref(), Some("v0.700.0-alpha.6"));
    let why = answer
        .real_alpha_skip
        .as_deref()
        .expect("says why a real alpha is skipped");
    assert!(
        why.contains("no fragment other than internal since v0.700.0-alpha.5"),
        "{why}"
    );
    let notes = notes.unwrap();
    assert!(notes.contains("v0.700.0-alpha.5"), "{notes}");

    // Where a real alpha follows, a dry run computes the same one and has no skip to report.
    repo.fragment("three", "fix");
    repo.commit("three");
    let real = repo.next(Stage::Alpha).unwrap();
    let (dry, _) = repo.dry_run();
    let dry = dry.unwrap();
    assert_eq!(dry.version, real.version);
    assert_eq!(dry.real_alpha_skip, None);
    assert_eq!(real.real_alpha_skip, None);
}

#[test]
fn a_dry_run_of_a_history_without_fragments_builds_the_first_alpha() {
    let repo = Repo::new("0.700.0");
    let (answer, notes) = repo.dry_run();
    let answer = answer.unwrap();
    assert_eq!(answer.version.as_deref(), Some("0.700.0-alpha.1"));
    assert!(answer.real_alpha_skip.is_some());
    notes.unwrap();
}

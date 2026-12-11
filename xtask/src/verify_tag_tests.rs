use super::*;
use crate::release_test_repo::Repo;

/// A repository at 0.700.0 whose `release/0.700` was cut from `main`, with the notes file and
/// one fragment, and `origin/release/0.700` at the cut.
fn cut() -> Repo {
    let repo = Repo::new("0.700.0");
    repo.fragment("a-feature", "feature", "NXS-1");
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n");
    repo.commit("notes");
    repo.git(&["switch", "-q", "-c", "release/0.700"]);
    let head = repo.head();
    repo.remote_branch("release/0.700", &head);
    repo
}

/// The final notes PR on the branch: the fragments go, the notes are edited.
fn final_notes(repo: &Repo) -> String {
    repo.remove("changes/a-feature.md");
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nCurated.\n");
    let head = repo.commit("final notes");
    repo.remote_branch("release/0.700", &head);
    head
}

fn verify_at(repo: &Repo, tag: &str, commit: &str) -> Result<Verified> {
    verify(
        repo.root(),
        &Opts {
            tag: tag.to_owned(),
            commit: commit.to_owned(),
            remote: "origin".to_owned(),
        },
    )
}

fn refused(repo: &Repo, tag: &str, commit: &str) -> String {
    format!("{:#}", verify_at(repo, tag, commit).unwrap_err())
}

#[test]
fn a_beta_on_its_release_branch_may_be_published() {
    let repo = cut();
    let head = repo.head();
    let ok = verify_at(&repo, "v0.700.0-beta.1", &head).unwrap();
    assert_eq!(
        ok,
        Verified {
            stage: "beta".into(),
            version: "0.700.0".into(),
            last_beta: None,
        }
    );
}

#[test]
fn a_later_beta_names_the_highest_beta_below_it() {
    let repo = cut();
    repo.tag("v0.700.0-beta.1");
    repo.commit("a fix");
    repo.tag("v0.700.0-beta.10");
    repo.commit("another fix");
    repo.tag("v0.700.0-beta.2");
    repo.commit("a third");
    let head = repo.head();
    repo.remote_branch("release/0.700", &head);
    let ok = verify_at(&repo, "v0.700.0-beta.11", &head).unwrap();
    assert_eq!(ok.last_beta.as_deref(), Some("v0.700.0-beta.10"));
    let ok = verify_at(&repo, "v0.700.0-beta.3", &head).unwrap();
    assert_eq!(
        ok.last_beta.as_deref(),
        Some("v0.700.0-beta.2"),
        "compared by number"
    );
}

#[test]
fn v1_the_tag_is_a_beta_or_a_release() {
    let repo = cut();
    let head = repo.head();
    let msg = refused(&repo, "v0.700.0-alpha.3", &head);
    assert!(msg.contains("alpha tags are not published"), "{msg}");
    for tag in ["0.700.0", "v0.700", "v0.700.0-rc.1", "v0.700.0-beta.0"] {
        let msg = refused(&repo, tag, &head);
        assert!(
            msg.contains("expected vX.Y.Z or vX.Y.Z-beta.N"),
            "{tag}: {msg}"
        );
    }
    let msg = refused(&repo, "v0.700.0-beta.1", "no-such-commit");
    assert!(msg.contains("is not a commit"), "{msg}");
}

#[test]
fn v2_the_version_is_the_workspace_version_at_the_commit() {
    let repo = cut();
    let head = repo.head();
    let msg = refused(&repo, "v0.701.0-beta.1", &head);
    assert!(
        msg.contains("0.701.0 is not the workspace version 0.700.0"),
        "{msg}"
    );
}

#[test]
fn v3_the_commit_is_on_the_release_branch() {
    let repo = Repo::new("0.700.0");
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n");
    let head = repo.commit("notes");
    let msg = refused(&repo, "v0.700.0-beta.1", &head);
    assert!(
        msg.contains("is not on release/0.700: origin/release/0.700 does not exist"),
        "{msg}"
    );
    let start = repo.git(&["rev-parse", "HEAD~1"]).trim().to_owned();
    repo.remote_branch("release/0.700", &start);
    let msg = refused(&repo, "v0.700.0-beta.1", &head);
    assert!(msg.ends_with("is not on release/0.700"), "{msg}");
}

#[test]
fn a_release_after_its_beta_and_the_final_notes_may_be_published() {
    let repo = cut();
    repo.tag("v0.700.0-beta.1");
    let head = final_notes(&repo);
    let ok = verify_at(&repo, "v0.700.0", &head).unwrap();
    assert_eq!(
        ok,
        Verified {
            stage: "release".into(),
            version: "0.700.0".into(),
            last_beta: Some("v0.700.0-beta.1".into()),
        }
    );
}

#[test]
fn v4_a_release_needs_a_beta() {
    let repo = cut();
    let head = final_notes(&repo);
    let msg = refused(&repo, "v0.700.0", &head);
    assert!(
        msg.contains("no beta of 0.700.0 exists; every release passes through beta"),
        "{msg}"
    );
}

#[test]
fn v5_a_release_sits_at_the_head_of_its_branch() {
    let repo = cut();
    repo.tag("v0.700.0-beta.1");
    let head = final_notes(&repo);
    let later = repo.commit("later");
    repo.remote_branch("release/0.700", &later);
    let msg = refused(&repo, "v0.700.0", &head);
    assert!(
        msg.contains("a release is tagged on the head of release/0.700"),
        "{msg}"
    );
}

#[test]
fn v6_a_release_changes_only_notes_and_fragments_since_its_beta() {
    let repo = cut();
    repo.tag("v0.700.0-beta.1");
    repo.write("crates/a/src/lib.rs", "// changed\n");
    repo.commit("product change");
    let head = final_notes(&repo);
    let msg = refused(&repo, "v0.700.0", &head);
    assert!(
        msg.contains(
            "since v0.700.0-beta.1 the following paths changed outside release-notes/ and \
             changes/: crates/a/src/lib.rs"
        ),
        "{msg}"
    );
}

#[test]
fn v7_a_release_leaves_no_fragment() {
    let repo = cut();
    repo.tag("v0.700.0-beta.1");
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nCurated.\n");
    let head = repo.commit("notes only");
    repo.remote_branch("release/0.700", &head);
    let msg = refused(&repo, "v0.700.0", &head);
    assert!(
        msg.contains("1 fragment is still in changes/ at v0.700.0") && msg.contains("a-feature.md"),
        "{msg}"
    );
}

#[test]
fn v8_the_notes_file_exists() {
    let repo = Repo::new("0.700.0");
    repo.git(&["switch", "-q", "-c", "release/0.700"]);
    let head = repo.head();
    repo.remote_branch("release/0.700", &head);
    let msg = refused(&repo, "v0.700.0-beta.1", &head);
    assert!(
        msg.contains("release-notes/0.700.0.md does not exist at v0.700.0-beta.1"),
        "{msg}"
    );
}

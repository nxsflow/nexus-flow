use super::*;
use crate::release_test_repo::Repo;

fn opts(version: &str, from: Option<&str>, push: bool) -> Opts {
    Opts {
        version: version.to_owned(),
        from: from.map(str::to_owned),
        push,
        remote: "origin".to_owned(),
        role: "pm".to_owned(),
    }
}

fn err(repo: &Repo, o: &Opts) -> String {
    format!("{:#}", cut(repo.root(), o).unwrap_err())
}

/// A repository at 0.700.0 with an origin, whose notes PR merged as the head of `main`.
fn notes_merged() -> (Repo, tempfile::TempDir) {
    let repo = Repo::new("0.700.0");
    let origin = repo.origin();
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n");
    repo.commit("the notes PR");
    repo.git(&["push", "-q", "origin", "main"]);
    (repo, origin)
}

#[test]
fn c1_the_version_is_plain() {
    let (repo, _origin) = notes_merged();
    for v in ["0.700", "0.700.0-beta.1", "v0.700.0"] {
        let msg = err(&repo, &opts(v, None, false));
        assert!(msg.contains("is not X.Y.Z"), "{v}: {msg}");
    }
}

#[test]
fn the_first_cut_of_a_minor_creates_the_branch_at_the_notes_merge() {
    let (repo, _origin) = notes_merged();
    let merge = repo.head();
    repo.commit("main moves on");
    let done = cut(repo.root(), &opts("0.700.0", Some(&merge), false)).unwrap();
    assert!(done.created);
    assert!(
        !done.committed,
        "main already says 0.700.0: nothing to commit"
    );
    assert_eq!(done.branch, "release/0.700");
    assert_eq!(
        repo.git(&["rev-parse", "release/0.700"]).trim(),
        merge,
        "the branch starts at --from"
    );
    assert_eq!(repo.on_origin("release/0.700"), None, "nothing pushed");
    let steps = &done.next_steps;
    assert!(steps.contains("git push origin release/0.700"), "{steps}");
    assert!(
        steps.contains("cargo xtask version set 0.701.0") && steps.contains("skip-changes"),
        "main is raised to the next minor in a PR: {steps}"
    );
    assert!(
        steps.contains("git tag v0.700.0-beta.1 release/0.700"),
        "{steps}"
    );
}

#[test]
fn a_cut_leaves_the_checkout_alone() {
    let (repo, _origin) = notes_merged();
    repo.write("scratch.txt", "untracked\n");
    let before = repo.head();
    cut(repo.root(), &opts("0.700.0", None, false)).unwrap();
    assert_eq!(repo.git(&["branch", "--show-current"]).trim(), "main");
    assert_eq!(repo.head(), before);
    assert_eq!(repo.read("scratch.txt"), "untracked\n");
    assert_eq!(
        repo.git(&["worktree", "list"]).lines().count(),
        1,
        "no worktree is left behind"
    );
}

#[test]
fn a_first_cut_writes_the_version_when_main_says_another() {
    let repo = Repo::new("0.699.0");
    let _origin = repo.origin();
    let done = cut(repo.root(), &opts("0.700.0", None, true)).unwrap();
    assert!(done.created && done.committed);
    let show = |path: &str| repo.git(&["show", &format!("release/0.700:{path}")]);
    assert!(show("Cargo.toml").contains("version = \"0.700.0\""));
    assert!(show("Cargo.lock").contains("version = \"0.700.0\""));
    let message = repo.git(&["log", "-1", "--format=%B", "release/0.700"]);
    assert!(
        message.starts_with("Set the version to 0.700.0 on release/0.700"),
        "{message}"
    );
    assert!(message.contains("Role: pm"), "{message}");
    assert_eq!(
        repo.on_origin("release/0.700").as_deref(),
        Some(repo.git(&["rev-parse", "release/0.700"]).trim()),
        "--push pushes the branch"
    );
    assert!(done
        .next_steps
        .contains("release/0.700 is pushed to origin"));
}

#[test]
fn c3_a_first_cut_refuses_a_branch_that_exists() {
    let (repo, _origin) = notes_merged();
    repo.git(&["branch", "release/0.700"]);
    let msg = err(&repo, &opts("0.700.0", None, false));
    assert!(
        msg.contains("release/0.700 already exists locally"),
        "{msg}"
    );
    repo.git(&["push", "-q", "origin", "release/0.700"]);
    repo.git(&["branch", "-D", "release/0.700"]);
    let msg = err(&repo, &opts("0.700.0", None, false));
    assert!(
        msg.contains("release/0.700 already exists on origin"),
        "{msg}"
    );
}

#[test]
fn a_patch_sets_its_version_on_the_head_of_the_existing_branch() {
    let (repo, _origin) = notes_merged();
    cut(repo.root(), &opts("0.700.0", None, true)).unwrap();
    let head = repo.git(&["rev-parse", "release/0.700"]).trim().to_owned();
    let done = cut(repo.root(), &opts("0.700.1", None, false)).unwrap();
    assert!(!done.created && done.committed);
    assert_eq!(
        repo.git(&["rev-parse", "release/0.700~1"]).trim(),
        head,
        "the version commit sits on the branch head"
    );
    assert!(repo
        .git(&["show", "release/0.700:Cargo.toml"])
        .contains("version = \"0.700.1\""));
    assert!(
        done.next_steps.contains("main needs no raise for a patch"),
        "{}",
        done.next_steps
    );
    assert!(done.next_steps.contains("v0.700.1-beta.1"));
}

#[test]
fn c4_a_patch_needs_the_branch_as_origin_has_it() {
    let (repo, _origin) = notes_merged();
    let msg = err(&repo, &opts("0.700.1", None, false));
    assert!(
        msg.contains("release/0.700 does not exist locally"),
        "{msg}"
    );
    cut(repo.root(), &opts("0.700.0", None, true)).unwrap();
    repo.git(&["switch", "-q", "release/0.700"]);
    repo.commit("local only");
    repo.git(&["switch", "-q", "main"]);
    let msg = err(&repo, &opts("0.700.1", None, false));
    assert!(msg.contains("release/0.700 differs from origin"), "{msg}");
    repo.git(&["push", "-q", "origin", "release/0.700"]);
    let main = repo.head();
    let msg = err(&repo, &opts("0.700.1", Some(&main), false));
    assert!(
        msg.contains("a patch is cut on the head of release/0.700"),
        "{msg}"
    );
}

#[test]
fn a_failed_first_cut_takes_its_branch_back() {
    let (repo, _origin) = notes_merged();
    // A fragment the schema refuses stops the version bump on the new branch.
    repo.write("changes/broken.md", "no frontmatter\n");
    repo.commit("a broken fragment");
    repo.write(
        "Cargo.toml",
        &repo.read("Cargo.toml").replace("0.700.0", "0.699.0"),
    );
    repo.commit("main says 0.699.0");
    let msg = err(&repo, &opts("0.700.0", None, false));
    assert!(msg.contains("broken.md"), "{msg}");
    assert!(
        repo.try_git(&[
            "rev-parse",
            "--verify",
            "--quiet",
            "refs/heads/release/0.700"
        ])
        .1
        .is_empty(),
        "the branch it created is gone"
    );
    assert_eq!(repo.git(&["worktree", "list"]).lines().count(), 1);
}

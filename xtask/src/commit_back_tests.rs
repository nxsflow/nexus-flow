use super::*;
use crate::release_test_repo::Repo;

/// A repository at 0.700.0: two fragments on `main`, the notes PR merged, `release/0.700` cut
/// there and `origin/main` at `main`. The checkout is on `main`.
fn cut() -> Repo {
    let repo = Repo::new("0.700.0");
    repo.fragment("a-feature", "feature", "NXS-1");
    repo.fragment("a-fix", "fix", "NXS-2");
    repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nDraft.\n");
    let merge = repo.commit("the notes PR");
    repo.git(&["branch", "release/0.700", &merge]);
    repo.remote_branch("main", &merge);
    repo
}

fn on_branch(repo: &Repo, f: impl FnOnce()) {
    repo.git(&["switch", "-q", "release/0.700"]);
    f();
    repo.git(&["switch", "-q", "main"]);
}

/// The final notes PR on the branch, then the stable tag; `main` moves on meanwhile.
fn stable(repo: &Repo) {
    on_branch(repo, || {
        repo.tag("v0.700.0-beta.1");
        repo.remove("changes/a-feature.md");
        repo.remove("changes/a-fix.md");
        repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nCurated.\n");
        repo.commit("final notes");
        repo.tag("v0.700.0");
    });
}

fn back(repo: &Repo, tag: &str, date: &str) -> Result<Vec<String>> {
    commit_back(
        repo.root(),
        &Opts {
            tag: tag.to_owned(),
            date: date.to_owned(),
            main: "origin/main".to_owned(),
        },
    )
}

fn index(repo: &Repo) -> serde_json::Value {
    serde_json::from_str(&repo.read("release-notes/index.json")).unwrap()
}

#[test]
fn a_beta_adds_its_index_entry_and_nothing_else() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    let did = back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    assert_eq!(
        index(&repo),
        serde_json::json!({"releases": [
            {"version": "0.700.0-beta.1", "stage": "beta", "tag": "v0.700.0-beta.1", "date": "2026-12-11",
             "relay": {"ncdb_relay": "0.5.0-beta.2", "protocol": 1}}
        ]})
    );
    assert_eq!(
        repo.git(&["status", "--porcelain"]).trim(),
        "M  release-notes/index.json"
    );
    assert_eq!(did, ["indexed v0.700.0-beta.1"]);
    assert!(
        repo.read("release-notes/index.json").ends_with("}\n"),
        "the file ends with a newline"
    );
}

#[test]
fn a_rerun_changes_nothing_and_a_different_entry_is_refused() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    let head = repo.commit("Beta v0.700.0-beta.1: index");
    repo.remote_branch("main", &head);
    let did = back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap();
    assert_eq!(did, ["v0.700.0-beta.1 is already indexed"]);
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "2026-12-12").unwrap_err()
    );
    assert!(msg.contains("already lists 0.700.0-beta.1"), "{msg}");
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "nothing written");
}

#[test]
fn the_index_stays_in_version_order() {
    let repo = cut();
    repo.write(
        "release-notes/index.json",
        "{\"releases\": [{\"version\": \"0.701.0-beta.1\", \"stage\": \"beta\", \"tag\": \
         \"v0.701.0-beta.1\", \"date\": \"2026-12-20\"}]}\n",
    );
    let head = repo.commit("a later line was indexed first");
    repo.remote_branch("main", &head);
    on_branch(&repo, || repo.tag("v0.700.0-beta.2"));
    back(&repo, "v0.700.0-beta.2", "2026-12-21").unwrap();
    let versions: Vec<String> = index(&repo)["releases"]
        .as_array()
        .unwrap()
        .iter()
        .map(|e| e["version"].as_str().unwrap().to_owned())
        .collect();
    assert_eq!(versions, ["0.700.0-beta.2", "0.701.0-beta.1"]);
}

#[test]
fn a_stable_archives_its_notes_and_removes_the_fragments_it_shipped() {
    let repo = cut();
    stable(&repo);
    // main moved on: one shipped fragment was edited there, and a new one came.
    repo.write(
        "changes/a-fix.md",
        &repo
            .read("changes/a-fix.md")
            .replace("A summary", "An edited summary"),
    );
    repo.fragment("a-later-feature", "feature", "NXS-3");
    let head = repo.commit("main moves on");
    repo.remote_branch("main", &head);

    let did = back(&repo, "v0.700.0", "2026-12-20").unwrap();
    assert_eq!(
        did,
        [
            "indexed v0.700.0",
            "archived release-notes/0.700.0.md as it stands at v0.700.0",
            "removed changes/a-feature.md",
            "kept changes/a-fix.md: it differs from the fragment v0.700.0 shipped",
        ]
    );
    assert_eq!(
        repo.read("release-notes/0.700.0.md"),
        "# 0.700.0\n\nCurated.\n"
    );
    assert!(!repo.exists("changes/a-feature.md"));
    assert!(repo.exists("changes/a-fix.md"));
    assert!(repo.exists("changes/a-later-feature.md"));
    assert_eq!(index(&repo)["releases"][0]["stage"], "release");
    let staged = repo.git(&["diff", "--cached", "--name-status"]);
    assert!(staged.contains("D\tchanges/a-feature.md"), "{staged}");
}

#[test]
fn it_refuses_before_writing_anything() {
    let repo = cut();
    on_branch(&repo, || repo.tag("v0.700.0-alpha.1"));
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-alpha.1", "2026-12-11").unwrap_err()
    );
    assert!(msg.contains("not a beta or release tag"), "{msg}");
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.9", "2026-12-11").unwrap_err()
    );
    assert!(msg.contains("v0.700.0-beta.9 does not exist"), "{msg}");
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "11.12.2026").unwrap_err()
    );
    assert!(msg.contains("YYYY-MM-DD"), "{msg}");
    repo.write("stray.txt", "x\n");
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap_err()
    );
    assert!(msg.contains("the working tree is not clean"), "{msg}");
    repo.remove("stray.txt");
    repo.commit("a local commit");
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap_err()
    );
    assert!(msg.contains("is not origin/main"), "{msg}");
    assert_eq!(repo.git(&["status", "--porcelain"]), "");
}

#[test]
fn a_fragment_left_on_main_must_pass_the_schema() {
    let repo = cut();
    repo.write("changes/broken.md", "no frontmatter\n");
    let head = repo.commit("a broken fragment on main");
    repo.remote_branch("main", &head);
    on_branch(&repo, || repo.tag("v0.700.0-beta.1"));
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.0-beta.1", "2026-12-11").unwrap_err()
    );
    assert!(msg.contains("broken.md"), "{msg}");
    assert_eq!(
        repo.git(&["status", "--porcelain"]),
        "",
        "the tree is put back"
    );
}

/// A patch version's notes live on `release/X.Y` alone until its stable (NXS-437): its beta's
/// commit-back carries the file to `main`, so the index entry it adds has its notes there.
#[test]
fn a_patch_beta_carries_its_notes_file_to_main() {
    let repo = cut();
    stable(&repo);
    on_branch(&repo, || {
        repo.write("release-notes/0.700.1.md", "# 0.700.1\n\nA fix.\n");
        repo.commit("the 0.700.1 notes");
        repo.tag("v0.700.1-beta.1");
    });
    assert!(!repo.exists("release-notes/0.700.1.md"));
    let did = back(&repo, "v0.700.1-beta.1", "2026-12-22").unwrap();
    assert_eq!(
        did,
        [
            "indexed v0.700.1-beta.1",
            "carried release-notes/0.700.1.md as it stands at v0.700.1-beta.1",
        ]
    );
    assert_eq!(
        repo.read("release-notes/0.700.1.md"),
        "# 0.700.1\n\nA fix.\n"
    );
    let staged = repo.git(&["diff", "--cached", "--name-status"]);
    assert!(staged.contains("A\trelease-notes/0.700.1.md"), "{staged}");
    assert!(
        repo.exists("changes/a-feature.md"),
        "a beta removes no fragment"
    );
}

/// A later beta of a version whose notes changed on the branch brings `main`'s copy up to the
/// notes that beta published.
#[test]
fn a_later_beta_brings_mains_notes_up_to_its_tag() {
    let repo = cut();
    on_branch(&repo, || {
        repo.tag("v0.700.0-beta.1");
        repo.write("release-notes/0.700.0.md", "# 0.700.0\n\nBeta 2.\n");
        repo.commit("notes for beta 2");
        repo.tag("v0.700.0-beta.2");
    });
    let did = back(&repo, "v0.700.0-beta.2", "2026-12-18").unwrap();
    assert_eq!(
        did,
        [
            "indexed v0.700.0-beta.2",
            "carried release-notes/0.700.0.md as it stands at v0.700.0-beta.2",
        ]
    );
    assert_eq!(
        repo.read("release-notes/0.700.0.md"),
        "# 0.700.0\n\nBeta 2.\n"
    );
}

#[test]
fn a_beta_without_its_notes_file_at_the_tag_is_refused() {
    let repo = cut();
    stable(&repo);
    on_branch(&repo, || repo.tag("v0.700.1-beta.1"));
    let msg = format!(
        "{:#}",
        back(&repo, "v0.700.1-beta.1", "2026-12-22").unwrap_err()
    );
    assert!(
        msg.contains("release-notes/0.700.1.md does not exist at v0.700.1-beta.1"),
        "{msg}"
    );
    assert_eq!(repo.git(&["status", "--porcelain"]), "", "nothing written");
}

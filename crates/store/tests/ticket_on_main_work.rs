//! Each work link's own `on_main` (RFC 0002, "Derived state"): a PR is on main when its recorded
//! commit is reachable from the base branch, or, without one, when a commit on the base branch
//! names the ticket's key and the PR's number, `(#n)`, in its title; a branch when its tip is
//! reachable; an artifact always. The fixtures have no remote: the local git is only read.

mod common;

use common::checkout::{artifact, branch, pr, Checkout};
use nexus_flow_store::tickets::{NewWork, WorkLink};

const PR: &str = "https://github.com/o/r/pull/12";

fn link<'a>(work: &'a [WorkLink], url_or_branch: &str) -> &'a WorkLink {
    work.iter()
        .find(|w| {
            w.url.as_deref() == Some(url_or_branch)
                || (w.kind == "branch" && w.branch.as_deref() == Some(url_or_branch))
        })
        .unwrap_or_else(|| panic!("no link {url_or_branch}"))
}

#[test]
fn a_pr_without_a_commit_is_on_main_when_a_title_names_its_key_and_number() {
    let checkout = Checkout::new("on-main-pr-number");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Squashed");
    let other = checkout.ticket(&opened, "Another");
    for url in [
        PR,
        "https://github.com/o/r/pull/13",
        "https://github.com/o/r/pull/14/",
        "https://example.com/no-number",
    ] {
        checkout.link(&opened, &ticket.key, pr(url));
    }
    checkout.commit(&format!("{}: squashed (#12)", ticket.key));
    checkout.commit(&format!("{}: another (#13)", other.key));
    checkout.commit(&format!("{} (#14) is followed", ticket.key));

    let work = checkout.show(&opened, &ticket.key).work;
    assert_eq!(link(&work, PR).on_main, Some(true));
    assert_eq!(
        link(&work, "https://github.com/o/r/pull/13").on_main,
        Some(false),
        "the number with another ticket's key"
    );
    assert_eq!(
        link(&work, "https://github.com/o/r/pull/14/").on_main,
        Some(true)
    );
    assert_eq!(
        link(&work, "https://example.com/no-number").on_main,
        Some(false)
    );
}

#[test]
fn a_pr_with_a_recorded_commit_is_on_main_when_that_commit_is_reachable() {
    let checkout = Checkout::new("on-main-pr-commit");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Merged");
    let merged = checkout.commit("A title that names nothing");
    checkout.git(&["checkout", "-q", "-b", "elsewhere"]);
    let elsewhere = checkout.commit("Not on main");
    checkout.git(&["checkout", "-q", "main"]);
    checkout.commit(&format!("{} (#13) but the commit is recorded", ticket.key));
    let with = |url: &str, commit: &str| NewWork {
        commit: Some(commit.to_owned()),
        state: Some("merged".to_owned()),
        ..pr(url)
    };
    checkout.link(&opened, &ticket.key, with(PR, &merged[..10]));
    checkout.link(
        &opened,
        &ticket.key,
        with("https://github.com/o/r/pull/13", &elsewhere),
    );
    checkout.link(
        &opened,
        &ticket.key,
        with("https://github.com/o/r/pull/15", "abcdef0123"),
    );

    let work = checkout.show(&opened, &ticket.key).work;
    assert_eq!(
        link(&work, PR).on_main,
        Some(true),
        "abbreviated, reachable"
    );
    assert_eq!(
        link(&work, "https://github.com/o/r/pull/13").on_main,
        Some(false),
        "a recorded commit off main wins over the title"
    );
    assert_eq!(
        link(&work, "https://github.com/o/r/pull/15").on_main,
        Some(false),
        "a commit the local git does not have"
    );
}

#[test]
fn a_branch_is_on_main_when_its_tip_is_reachable() {
    let checkout = Checkout::new("on-main-branch");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Branches");
    checkout.git(&["branch", "merged"]);
    checkout.git(&["checkout", "-q", "-b", "ahead"]);
    let ahead = checkout.commit("Not merged yet");
    checkout.git(&["checkout", "-q", "main"]);
    checkout.git(&["update-ref", "refs/remotes/origin/remote-only", "main"]);
    checkout.git(&["update-ref", "refs/remotes/origin/remote-ahead", &ahead]);
    for name in ["merged", "ahead", "remote-only", "remote-ahead", "gone"] {
        checkout.link(&opened, &ticket.key, branch(name));
    }
    checkout.commit("Main moves on");

    let work = checkout.show(&opened, &ticket.key).work;
    let on = |name| link(&work, name).on_main;
    assert_eq!(on("merged"), Some(true));
    assert_eq!(on("ahead"), Some(false));
    assert_eq!(on("remote-only"), Some(true), "a remote's tracking branch");
    assert_eq!(on("remote-ahead"), Some(false));
    assert_eq!(
        on("gone"),
        Some(false),
        "a branch the local git does not have"
    );
    assert_eq!(checkout.git(&["remote"]), "", "no remote to fetch from");
}

#[test]
fn an_artifact_is_always_on_main_and_a_pr_branch_is_not_its_tip() {
    let checkout = Checkout::new("on-main-link-kinds");
    let opened = checkout.opened();
    let ticket = checkout.ticket(&opened, "Kinds");
    checkout.git(&["branch", "merged"]);
    checkout.link(&opened, &ticket.key, artifact("https://example.com/post"));
    checkout.link(
        &opened,
        &ticket.key,
        NewWork {
            branch: Some("merged".to_owned()),
            ..pr(PR)
        },
    );

    let work = checkout.show(&opened, &ticket.key).work;
    assert_eq!(link(&work, "https://example.com/post").on_main, Some(true));
    assert_eq!(
        link(&work, PR).on_main,
        Some(false),
        "a PR is on main by its commit or its number, not by its branch"
    );
}

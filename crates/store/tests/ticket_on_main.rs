//! A ticket's `done` and `on_main` (RFC 0002, "Derived state"; RFC 0001, "Derived state"): a
//! ticket is done when it is closed as done, and a done ticket is on main when a commit reachable
//! from the base branch, `[git] base`, names its key in its title, a range of one tag included,
//! when one of its PR or branch work links is on main (NXS-450), or when every work link of it
//! is an artifact. A ticket that is not done is not on main. A
//! caller without a checkout gets `null`. The local git is only read: the fixtures have no
//! remote, or one no fetch could reach.

mod common;

use common::block_on;

use common::checkout::{artifact, branch, pr, Checkout};
use nexus_flow_store::config::Config;
use nexus_flow_store::opened::Opened;
use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::tickets::{self, NewTicket, NewWork, Ticket};

/// The tag of the device's keys, from a key such as `ab.1`.
fn tag(ticket: &Ticket) -> String {
    ticket.key.split('.').next().unwrap().to_owned()
}

/// A tag other than `tag`.
fn other(tag: &str) -> &'static str {
    if tag == "zz" {
        "zy"
    } else {
        "zz"
    }
}

fn on_main(checkout: &Checkout, opened: &Opened, ticket: &Ticket) -> Option<bool> {
    checkout.show(opened, &ticket.key).derived.on_main
}

#[test]
fn a_done_ticket_is_on_main_once_a_squash_title_on_the_base_branch_names_its_key() {
    let checkout = Checkout::new("on-main-squash");
    let opened = checkout.opened();
    let merged = checkout.done(&opened, "Merged");
    let unnamed = checkout.done(&opened, "Not named");
    let open = checkout.ticket(&opened, "Named but open");
    let elsewhere = checkout.done(&opened, "Named on another branch");
    checkout.commit(&format!("{}: merged (#12)", merged.key));
    checkout.commit(&format!("Fix the thing ({})", open.key));
    checkout.git(&["checkout", "-q", "-b", "elsewhere"]);
    checkout.commit(&format!("{} on a branch not merged", elsewhere.key));
    checkout.git(&["checkout", "-q", "main"]);

    let shown = checkout.show(&opened, &merged.key);
    assert_eq!(shown.derived.done, Some(true));
    assert_eq!(shown.derived.on_main, Some(true));
    assert_eq!(on_main(&checkout, &opened, &unnamed), Some(false));
    let open = checkout.show(&opened, &open.key);
    assert_eq!(open.derived.done, Some(false));
    assert_eq!(open.derived.on_main, Some(false), "not done: not on main");
    assert_eq!(on_main(&checkout, &opened, &elsewhere), Some(false));
    assert_eq!(checkout.git(&["remote"]), "", "no remote to fetch from");
}

#[test]
fn a_ticket_closed_as_anything_but_done_is_neither_done_nor_on_main() {
    let checkout = Checkout::new("on-main-canceled");
    let opened = checkout.opened();
    let canceled = checkout.ticket(&opened, "Canceled");
    checkout.close(&opened, &canceled.id, "canceled");
    checkout.commit(&format!("{}: named anyway", canceled.key));

    let shown = checkout.show(&opened, &canceled.key);
    assert_eq!(shown.derived.done, Some(false));
    assert_eq!(shown.derived.on_main, Some(false));
}

#[test]
fn a_key_is_named_only_as_a_whole_token() {
    let checkout = Checkout::new("on-main-token");
    let opened = checkout.opened();
    let first = checkout.done(&opened, "The first");
    let tag = tag(&first);
    checkout.commit(&format!("{tag}.10: a longer number"));
    checkout.commit(&format!("x{tag}.1 is no key"));
    checkout.commit(&format!("{tag}.01 is no key either"));

    assert_eq!(on_main(&checkout, &opened, &first), Some(false));

    checkout.commit(&format!("Merge branch '{tag}.1-the-first'"));
    assert_eq!(on_main(&checkout, &opened, &first), Some(true));
}

#[test]
fn a_range_names_every_key_of_its_tag_from_its_first_to_its_last() {
    let checkout = Checkout::new("on-main-range");
    let opened = checkout.opened();
    let tickets: Vec<Ticket> = (1..=5)
        .map(|n| checkout.done(&opened, &format!("Ticket {n}")))
        .collect();
    let tag = tag(&tickets[0]);
    checkout.commit(&format!("{tag}.2..{tag}.4: three at once"));

    let on: Vec<Option<bool>> = tickets
        .iter()
        .map(|t| on_main(&checkout, &opened, t))
        .collect();
    assert_eq!(
        on,
        [Some(false), Some(true), Some(true), Some(true), Some(false)]
    );
}

#[test]
fn a_range_never_spans_two_tags() {
    let checkout = Checkout::new("on-main-range-tags");
    let opened = checkout.opened();
    let tickets: Vec<Ticket> = (1..=5)
        .map(|n| checkout.done(&opened, &format!("Ticket {n}")))
        .collect();
    let tag = tag(&tickets[0]);
    let other = other(&tag);
    checkout.commit(&format!("{tag}.1..{other}.9: across two tags"));
    checkout.commit(&format!("{other}.1..{tag}.5: back across"));
    checkout.commit(&format!("{tag}.4..{tag}.2: backwards"));

    let on: Vec<Option<bool>> = tickets
        .iter()
        .map(|t| on_main(&checkout, &opened, t))
        .collect();
    assert_eq!(
        on,
        [Some(true), Some(true), Some(false), Some(true), Some(true)],
        "a range that is no range names its two ends, and nothing between them"
    );
}

#[test]
fn a_done_ticket_whose_work_is_all_artifacts_is_on_main() {
    let checkout = Checkout::new("on-main-artifact");
    let opened = checkout.opened();
    let published = checkout.ticket(&opened, "Published");
    checkout.link(
        &opened,
        &published.key,
        artifact("https://example.com/post"),
    );
    checkout.link(
        &opened,
        &published.key,
        artifact("https://example.com/text"),
    );
    let open = checkout.ticket(&opened, "Not done yet");
    checkout.link(&opened, &open.key, artifact("https://example.com/draft"));
    let mixed = checkout.ticket(&opened, "Mixed");
    checkout.link(&opened, &mixed.key, artifact("https://example.com/mixed"));
    checkout.link(&opened, &mixed.key, branch("not-merged"));
    let bare = checkout.done(&opened, "No work at all");
    checkout.close(&opened, &published.id, "done");
    checkout.close(&opened, &mixed.id, "done");

    let shown = checkout.show(&opened, &published.key);
    assert_eq!(shown.derived.on_main, Some(true));
    assert!(shown.work.iter().all(|w| w.on_main == Some(true)));
    assert_eq!(on_main(&checkout, &opened, &open), Some(false));
    assert_eq!(on_main(&checkout, &opened, &mixed), Some(false));
    assert_eq!(on_main(&checkout, &opened, &bare), Some(false));
}

/// NXS-450, the owner's option A: a done ticket is also on main when one of its PR or branch work
/// links is, though no title names its key, as for a ticket whose commits name it by an old key.
#[test]
fn a_done_ticket_is_on_main_when_one_of_its_pr_or_branch_links_is() {
    let checkout = Checkout::new("on-main-by-link");
    let opened = checkout.opened();
    let merged = checkout.commit("NEX-130: named by an old key");
    checkout.git(&["branch", "merged"]);
    checkout.git(&["checkout", "-q", "-b", "ahead"]);
    let ahead = checkout.commit("Not merged yet");
    checkout.git(&["checkout", "-q", "main"]);
    checkout.commit("Main moves on");
    let recorded = |commit: &str, n: u32| NewWork {
        commit: Some(commit.to_owned()),
        state: Some("merged".to_owned()),
        ..pr(&format!("https://github.com/o/r/pull/{n}"))
    };

    let by_pr = checkout.ticket(&opened, "By its PR");
    checkout.link(&opened, &by_pr.key, recorded(&merged, 1));
    let by_branch = checkout.ticket(&opened, "By its branch");
    checkout.link(&opened, &by_branch.key, branch("merged"));
    let one_of_two = checkout.ticket(&opened, "One of two");
    checkout.link(&opened, &one_of_two.key, recorded(&ahead, 2));
    checkout.link(&opened, &one_of_two.key, branch("merged"));
    let with_artifact = checkout.ticket(&opened, "Beside an artifact");
    checkout.link(
        &opened,
        &with_artifact.key,
        artifact("https://example.com/post"),
    );
    checkout.link(&opened, &with_artifact.key, branch("merged"));
    let not_merged = checkout.ticket(&opened, "Not merged");
    checkout.link(&opened, &not_merged.key, recorded(&ahead, 3));
    checkout.link(&opened, &not_merged.key, branch("ahead"));
    checkout.link(&opened, &not_merged.key, branch("gone"));
    let open = checkout.ticket(&opened, "Merged but open");
    checkout.link(&opened, &open.key, branch("merged"));
    for ticket in [&by_pr, &by_branch, &one_of_two, &with_artifact, &not_merged] {
        checkout.close(&opened, &ticket.id, "done");
    }

    assert_eq!(on_main(&checkout, &opened, &by_pr), Some(true));
    assert_eq!(on_main(&checkout, &opened, &by_branch), Some(true));
    assert_eq!(
        on_main(&checkout, &opened, &one_of_two),
        Some(true),
        "one link suffices"
    );
    assert_eq!(on_main(&checkout, &opened, &with_artifact), Some(true));
    assert_eq!(on_main(&checkout, &opened, &not_merged), Some(false));
    assert_eq!(
        on_main(&checkout, &opened, &open),
        Some(false),
        "not done: not on main"
    );
}

#[test]
fn the_base_branch_is_the_one_nexus_flow_toml_names_local_or_a_remotes() {
    let checkout = Checkout::new("on-main-base");
    let root = RepoRoot::find(&checkout.repo()).unwrap();
    let mut config = Config::read(&root).unwrap();
    config.base = "trunk".to_owned();
    std::fs::remove_file(checkout.repo().join("nexus-flow.toml")).unwrap();
    config.write_new(&checkout.repo()).unwrap();
    let opened = checkout.opened();
    let on_trunk = checkout.done(&opened, "On trunk");
    let on_main_only = checkout.done(&opened, "On main only");
    checkout.git(&["checkout", "-q", "-b", "side"]);
    let trunk = checkout.commit(&format!("{}: on trunk", on_trunk.key));
    checkout.git(&["checkout", "-q", "main"]);
    checkout.commit(&format!("{}: on main, not trunk", on_main_only.key));
    checkout.git(&[
        "remote",
        "add",
        "origin",
        "https://nexus-flow.invalid/unreachable.git",
    ]);
    checkout.git(&["update-ref", "refs/remotes/origin/trunk", &trunk]);

    assert_eq!(
        on_main(&checkout, &opened, &on_trunk),
        Some(true),
        "origin/trunk, read from the local git"
    );
    assert_eq!(on_main(&checkout, &opened, &on_main_only), Some(false));
}

#[test]
fn without_a_checkout_on_main_is_null() {
    let checkout = Checkout::new("on-main-no-checkout");
    let opened = checkout.opened();
    let merged = checkout.done(&opened, "Merged");
    let published = checkout.ticket(&opened, "Published");
    checkout.link(
        &opened,
        &published.key,
        artifact("https://example.com/post"),
    );
    checkout.close(&opened, &published.id, "done");
    checkout.commit(&format!("{}: merged", merged.key));
    drop(opened);

    let by_id = checkout.without_checkout();
    let merged = checkout.show(&by_id, &merged.key);
    let published = checkout.show(&by_id, &published.key);

    assert_eq!(merged.derived.done, Some(true));
    assert_eq!(merged.derived.on_main, None);
    assert_eq!(published.derived.on_main, None);
    assert_eq!(published.work[0].on_main, None);
}

#[test]
fn a_checkout_that_is_no_git_repository_knows_only_artifacts() {
    let checkout = Checkout::new("on-main-no-git");
    std::fs::remove_dir_all(checkout.repo().join(".git")).unwrap();
    let opened = checkout.opened();
    let unknown = checkout.done(&opened, "Unknown");
    let published = checkout.ticket(&opened, "Published");
    checkout.link(
        &opened,
        &published.key,
        artifact("https://example.com/post"),
    );
    checkout.close(&opened, &published.id, "done");
    let open = checkout.ticket(&opened, "Open");

    assert_eq!(on_main(&checkout, &opened, &unknown), None);
    assert_eq!(on_main(&checkout, &opened, &published), Some(true));
    assert_eq!(on_main(&checkout, &opened, &open), Some(false));
}

#[test]
fn each_dependency_shows_whether_it_is_done_and_on_main() {
    let checkout = Checkout::new("on-main-deps");
    let opened = checkout.opened();
    let merged = checkout.done(&opened, "Merged");
    let stacked = checkout.done(&opened, "Done, not yet on main");
    let open = checkout.ticket(&opened, "Open");
    checkout.commit(&format!("{}: merged", merged.key));
    let dependent = block_on(tickets::create(
        &opened,
        NewTicket {
            kind: "feature".to_owned(),
            title: "Waits for three".to_owned(),
            description: "Why it exists".to_owned(),
            depends_on: vec![merged.key.clone(), stacked.key.clone(), open.key.clone()],
            ..NewTicket::default()
        },
    ))
    .unwrap();

    let deps: Vec<(Option<bool>, Option<bool>)> = checkout
        .show(&opened, &dependent.key)
        .deps
        .iter()
        .map(|e| (e.done, e.on_main))
        .collect();
    assert_eq!(
        deps,
        [
            (Some(true), Some(true)),
            (Some(true), Some(false)),
            (Some(false), Some(false))
        ]
    );
}

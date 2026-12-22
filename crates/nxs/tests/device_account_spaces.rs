//! The account's other devices hold their role in every space of the account, end to end (G6,
//! criterion 3; NXS-552). NoCentralDB adds them to each space a device of the account administers
//! (its RFC 0010, "Which spaces a new device joins"); `nxs init` in a further repository, and `nxs
//! device pair` on a device that holds several spaces, write their `spaceMember` records there, so
//! `nxs member list` shows them with the role the account holds.

mod common;

use std::fs;
use std::path::Path;

use common::{json, nxs, options, scratch, stdout};
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` as the second device, with the data directory `base/new-data`.
fn second(base: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = base.join("new-data");
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    nxs::run(argv, dir, || Ok(options(&data)))
}

/// Pairs the second device into the first device's account through the checkout `repo`; gives
/// the second device's member id.
fn pair(base: &Path, repo: &Path) -> String {
    let requested = second(base, repo, &["device", "join", "--request"]);
    assert_eq!(requested.code, 0, "{}", stdout(&requested));
    let requested = json(&requested);
    let invitation = requested["invitation"].as_str().unwrap();
    let paired = nxs(base, repo, &["device", "pair", invitation]);
    assert_eq!(paired.code, 0, "{}", stdout(&paired));
    let answer = json(&paired)["answer"].as_str().unwrap().to_owned();
    let completed = second(base, repo, &["device", "join", "--answer", &answer]);
    assert_eq!(completed.code, 0, "{}", stdout(&completed));
    requested["member_id"].as_str().unwrap().to_owned()
}

/// Runs `nxs init` as the first device in a new checkout `name` beside `repo`.
fn init(base: &Path, name: &str) -> std::path::PathBuf {
    let repo = base.join(name);
    fs::create_dir_all(&repo).unwrap();
    let outcome = nxs(base, &repo, &["init"]);
    assert_eq!(outcome.code, 0, "{}", stdout(&outcome));
    repo
}

/// The role `nxs member list` in `repo`, run by the first device, gives `member`.
fn role_in(base: &Path, repo: &Path, member: &str) -> serde_json::Value {
    let listed = json(&nxs(base, repo, &["member", "list"]));
    let row = listed
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["member"] == member)
        .cloned()
        .expect("the second device is a member");
    row["role"].clone()
}

#[test]
fn a_repository_initialised_after_the_second_device_paired_gives_it_its_role() {
    let base = scratch("device-account-spaces-init");
    let alpha = init(&base, "repo");
    let member = pair(&base, &alpha);

    let beta = init(&base, "beta");

    assert_eq!(role_in(&base, &beta, &member), "owner");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn pairing_gives_the_second_device_its_role_in_every_space_the_first_holds() {
    let base = scratch("device-account-spaces-pair");
    let alpha = init(&base, "repo");
    let beta = init(&base, "beta");

    let member = pair(&base, &alpha);

    assert_eq!(role_in(&base, &alpha, &member), "owner");
    assert_eq!(role_in(&base, &beta, &member), "owner");
    fs::remove_dir_all(&base).unwrap();
}

//! The merge of a second copy of the project in the setup of `nxs sync` (RFC 0012, "When a second
//! copy of the project merges"; NXS-554): on a machine whose `nxs init` created a space of the
//! project before any sign-in, and made tickets there, the setup pairs into the person's account
//! beside the account the device holds, brings the account's spaces in, finds the space of the same
//! origin, and copies the copy's tickets into it without a question before `nexus-flow.toml` names
//! it, reporting afterwards what it copied, in a terminal or without one (NXS-603, NXS-605). A
//! fresh copy uses the account's space instead of creating a second one. A merge that stopped is
//! carried on by the next `nxs sync`.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::path::Path;
use std::process::Command;

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::testing::merge::stop_merge;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh, Second};

const ORIGIN: &str = "git@github.com:nxsflow/nexus-flow.git";

/// Runs git in `dir`, with no machine configuration; fails the test when git fails.
fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .arg("-C")
        .arg(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .args(["-c", "init.defaultBranch=main"])
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Makes `dir` a checkout whose remote `origin` is `url`.
fn with_origin(dir: &Path, url: &str) {
    git(dir, &["init", "-q"]);
    git(dir, &["remote", "add", "origin", url]);
}

/// The first machine set up, with the browser paired into its account and the project's space
/// carrying the origin [`ORIGIN`]; the space's id.
fn first_machine(test: &str) -> (Fresh, String) {
    let f = Fresh::new(test);
    with_origin(&f.repo, ORIGIN);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let again = f.nxs(&["sync", "--json"]);
    assert_eq!(again.code, 0, "{}", stdout(&again));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity);
    let toml: toml::Value = toml::from_str(&f.toml()).unwrap();
    let space = toml["space"]["repository"].as_str().unwrap().to_owned();
    (f, space)
}

/// A second machine whose `nxs init` ran in a checkout of the same origin before any sign-in.
fn second_copy(f: &Fresh) -> Second {
    let second = f.second_with_init("repo2");
    with_origin(&second.repo, "https://github.com/NxsFlow/Nexus-Flow");
    second
}

/// Writes a ticket with a note on `second`, before it is in the person's account.
fn a_ticket_with_a_note(second: &Second) {
    let ticket = second.nxs(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Written on the second machine",
        "--description",
        "Only on this machine",
        "--json",
    ]);
    assert_eq!(ticket.code, 0, "{}", stdout(&ticket));
    let key = json(&ticket)["key"].as_str().unwrap().to_owned();
    let note = second.nxs(&["ticket", "note", &key, "A note of the copy"]);
    assert_eq!(note.code, 0, "{}", stdout(&note));
}

/// The repository space `nexus-flow.toml` names on `second`.
fn named(second: &Second) -> String {
    let toml: toml::Value = toml::from_str(&second.toml()).unwrap();
    toml["space"]["repository"].as_str().unwrap().to_owned()
}

/// The titles of the tickets `nxs ticket list` shows on `second`.
fn titles(second: &Second) -> Vec<String> {
    let listed = second.nxs(&["ticket", "list", "--json"]);
    assert_eq!(listed.code, 0, "{}", stdout(&listed));
    let printed = json(&listed);
    let items = printed.as_array().cloned().expect("a list of tickets");
    let mut titles: Vec<String> = items
        .iter()
        .map(|t| t["title"].as_str().unwrap().to_owned())
        .collect();
    titles.sort();
    titles
}

/// The first machine set up with a space of no origin yet, and a second machine whose copy holds a
/// ticket with a note: the second machine's setup pairs it, finds no space to merge into, and stops
/// with conflict, leaving `nexus-flow.toml` naming the copy.
fn paired_without_a_space(test: &str) -> (Fresh, Second, String) {
    let f = Fresh::new(test);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity);
    let second = second_copy(&f);
    a_ticket_with_a_note(&second);
    let old = named(&second);
    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(
        json(&out)["error"]["kind"],
        "conflict",
        "{}\n{said}",
        stdout(&out)
    );
    assert_eq!(named(&second), old);
    (f, second, old)
}

/// Gives the account a space of the copy's origin, on the first machine, only now; its id.
fn a_late_space(f: &Fresh) -> String {
    let late = Second {
        data: f.base.join("data"),
        host: f.host.clone(),
        repo: f.base.join("repo3"),
    };
    std::fs::create_dir_all(&late.repo).unwrap();
    with_origin(&late.repo, ORIGIN);
    let init = late.nxs(&["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
    let synced = late.nxs(&["sync", "--json"]);
    assert_eq!(synced.code, 0, "{}", stdout(&synced));
    named(&late)
}

#[test]
fn a_copy_with_a_ticket_merges_into_the_account_s_space_without_a_question() {
    let (f, into) = first_machine("setup-merge");
    let second = second_copy(&f);
    a_ticket_with_a_note(&second);
    let old = named(&second);

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(!said.contains("[Y/n]"), "the merge asks nothing: {said}");
    assert!(
        said.contains("This copy merged into nxsflow/nexus-flow: 1 ticket, 0 decisions, 1 note"),
        "{said}"
    );
    assert!(
        said.contains("The copy stays on this machine as it was."),
        "{said}"
    );
    assert!(
        said.contains("nexus-flow.toml names the account's space: commit it"),
        "{said}"
    );
    let printed = json(&out);
    assert_eq!(
        printed["setup"]["merged"],
        serde_json::json!([{
            "old": old,
            "into": into,
            "tickets": 1,
            "decisions": 0,
            "notes": 1,
            "shared_keys": 0,
        }]),
        "{printed}"
    );
    assert_eq!(
        printed["setup"]["rehomed"],
        serde_json::json!([]),
        "{printed}"
    );
    assert_eq!(
        named(&second),
        into,
        "nexus-flow.toml names the account's space"
    );
    assert_eq!(titles(&second), ["Written on the second machine"]);
}

#[test]
fn without_a_terminal_the_setup_merges_the_copy_as_well() {
    let (f, into) = first_machine("setup-merge-no-terminal");
    let second = second_copy(&f);
    a_ticket_with_a_note(&second);

    let out = second.nxs(&["sync", "--stage", "staging", "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["setup"]["merged"][0]["into"], into, "{printed}");
    assert_eq!(printed["setup"]["merged"][0]["tickets"], 1, "{printed}");
    assert_eq!(named(&second), into);
    assert_eq!(titles(&second), ["Written on the second machine"]);
}

/// A person who leaves the menu of spaces to merge into with Esc and presses Enter at every other
/// question.
fn esc_at_the_menu(question: &str) -> String {
    match question.contains("Which space should this copy merge into?") {
        true => "\u{1b}".to_owned(),
        false => String::new(),
    }
}

#[test]
fn a_merge_that_stopped_is_carried_on_by_the_next_sync() {
    // Two spaces of the copy's origin: the setup shows the menu, and Esc leaves the device paired
    // and caught up, with nothing merged yet.
    let (f, into) = first_machine("setup-merge-stopped");
    a_late_space(&f);
    let second = second_copy(&f);
    a_ticket_with_a_note(&second);
    let (out, said) = second.in_terminal(&["sync", "--json"], &esc_at_the_menu);
    assert_eq!(out.code, 130, "{}\n{said}", stdout(&out));
    let setup = options(&second.data);
    assert!(
        block_on(stop_merge(&second.repo, &setup.data, setup.keys, &into, 1)),
        "the merge stopped half way"
    );
    let refused = second.nxs(&["ticket", "list", "--json"]);
    assert_eq!(
        json(&refused)["error"]["kind"],
        "conflict",
        "{}",
        stdout(&refused)
    );
    assert!(
        stdout(&refused).contains("nxs sync"),
        "{}",
        stdout(&refused)
    );

    let synced = second.nxs(&["sync", "--json"]);

    assert_eq!(synced.code, 0, "{}", stdout(&synced));
    assert_eq!(named(&second), into);
    assert_eq!(
        titles(&second),
        ["Written on the second machine"],
        "every ticket once"
    );
}

#[test]
fn a_fresh_copy_uses_the_account_s_space_instead_of_a_second_one() {
    let (f, into) = first_machine("setup-merge-fresh");
    let second = second_copy(&f);

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(
        said.contains("This copy uses your account's space nxsflow/nexus-flow"),
        "{said}"
    );
    assert!(!said.contains("[Y/n]"), "a fresh copy is not asked: {said}");
    assert!(!said.contains("moved into your account"), "{said}");
    let printed = json(&out);
    assert_eq!(
        printed["setup"]["rehomed"],
        serde_json::json!([]),
        "{printed}"
    );
    assert_eq!(printed["setup"]["merged"][0]["into"], into, "{printed}");
    assert_eq!(printed["setup"]["merged"][0]["tickets"], 0, "{printed}");
    assert_eq!(named(&second), into);
}

#[test]
fn a_space_that_reaches_the_device_after_its_first_catch_up_is_merged_into_by_the_next_sync() {
    // The first machine's space has no origin yet, so the second machine's first catch-up finds no
    // space to merge into, and its setup stops with conflict.
    let (f, second, _) = paired_without_a_space("setup-merge-late");
    let into = a_late_space(&f);

    let out = second.nxs(&["sync", "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(
        named(&second),
        into,
        "the next sync merged into the late space, without a terminal and without a question"
    );
    assert_eq!(titles(&second), ["Written on the second machine"]);
}

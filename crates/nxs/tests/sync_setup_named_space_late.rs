//! A new device whose checkout names a space of the person's account, which reaches the device
//! only some seconds after it was paired (NXS-701): the pairing side adds it to the spaces it holds
//! at once, and a device of the account that holds another space adds it there only when it next
//! syncs. The sync setup waits for the space `nexus-flow.toml` names, not for a list of spaces
//! that stayed the same for two seconds. When the file names the account the device joined, a
//! space that never comes ends in `timeout`, not in `conflict`; the file keeps its id either way.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh, Second};

/// How long the first machine waits, once the browser paired the new device, before it syncs the
/// project's space: more than the two seconds after which the catch-up takes a list of spaces
/// that stayed the same as complete.
const LATE: Duration = Duration::from_secs(4);

/// The first machine set up with the browser, whose account the backend knows as the person's;
/// the first machine in a second checkout, `project`, in which it created the project's space
/// with `nxs init` and did not sync it, so that the browser does not hold it; and a new machine
/// whose clone holds a copy of that checkout's `nexus-flow.toml`, naming the person's account
/// when `names_account`. Also the account's identity.
fn machines(test: &str, names_account: bool) -> (Fresh, Second, Second, String) {
    let f = Fresh::new(test);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity.clone());
    let first = Second {
        data: f.base.join("data"),
        host: f.host.clone(),
        repo: f.base.join("project"),
    };
    fs::create_dir_all(&first.repo).unwrap();
    let init = first.nxs(&["init"]);
    assert_eq!(init.code, 0, "{}", stdout(&init));
    let mut new = f.second();
    new.repo = f.base.join("clone");
    fs::create_dir_all(&new.repo).unwrap();
    let mut toml: toml::Table = toml::from_str(&first.toml()).unwrap();
    if names_account {
        let sync = toml
            .entry("sync")
            .or_insert_with(|| toml::Value::Table(toml::Table::new()));
        sync.as_table_mut()
            .unwrap()
            .insert("account".to_owned(), identity.clone().into());
    }
    fs::write(new.repo.join("nexus-flow.toml"), toml.to_string()).unwrap();
    (f, first, new, identity)
}

/// The repository space `nexus-flow.toml` names on `machine`.
fn named(machine: &Second) -> String {
    let toml: toml::Value = toml::from_str(&machine.toml()).unwrap();
    toml["space"]["repository"].as_str().unwrap().to_owned()
}

/// Runs the setup on `new` while `first` syncs the project's space [`LATE`] after the browser
/// paired `new`; what the setup gave, with what it wrote to the terminal.
fn with_the_space_late(first: Second, new: &Second) -> (nxs::Outcome, String) {
    let host = new.host.clone();
    let late = thread::spawn(move || {
        let until = Instant::now() + Duration::from_secs(120);
        while host.browser_paired_within(Duration::ZERO).is_none() && Instant::now() < until {
            thread::sleep(Duration::from_millis(50));
        }
        thread::sleep(LATE);
        let synced = first.nxs(&["sync", "--json"]);
        assert_eq!(synced.code, 0, "{}", stdout(&synced));
    });
    let outcome = new.in_terminal(&["sync", "--json"], &enter);
    late.join().unwrap();
    outcome
}

fn syncs_the_late_space(test: &str, names_account: bool) {
    let (_f, first, new, identity) = machines(test, names_account);
    // Long enough for the first machine's sync, which the wait without the account bounds.
    *new.host.named_space_wait.lock().unwrap() = Some(Duration::from_secs(60));
    let old = named(&new);

    let (out, said) = with_the_space_late(first, &new);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    assert_eq!(printed["setup"]["account"], "pair", "{printed}");
    assert_eq!(printed["setup"]["space"]["how"], "named", "{printed}");
    assert_eq!(named(&new), old, "nexus-flow.toml keeps its id");
    assert!(
        said.contains("Waiting for your account to add this machine to the project's space"),
        "{said}"
    );
    let joined = block_on(Engine::device_account_with(options(&new.data))).unwrap();
    assert_eq!(joined.as_deref(), Some(identity.as_str()));
    let members = new.nxs(&["member", "list", "--json"]);
    assert_eq!(
        members.code,
        0,
        "the named space synced: {}",
        stdout(&members)
    );
}

#[test]
fn a_named_space_of_the_files_account_that_arrives_late_is_synced_not_a_conflict() {
    syncs_the_late_space("late-account", true);
}

#[test]
fn a_named_space_that_arrives_late_is_synced_when_the_file_names_no_account() {
    syncs_the_late_space("late-no-account", false);
}

#[test]
fn a_named_space_of_the_files_account_that_never_arrives_ends_in_timeout_not_conflict() {
    let (_f, _first, new, identity) = machines("late-never", true);
    *new.host.project_space_wait.lock().unwrap() = Some(Duration::from_secs(5));
    let old = named(&new);

    let (out, said) = new.in_terminal(&["sync", "--json"], &enter);

    let printed = json(&out);
    assert_eq!(
        printed["error"]["kind"],
        "timeout",
        "{}\n{said}",
        stdout(&out)
    );
    let message = printed["error"]["msg"].as_str().unwrap();
    assert!(
        message.contains("the project's space that nexus-flow.toml names")
            && message.contains("run nxs sync again"),
        "{message}"
    );
    assert_eq!(named(&new), old, "nexus-flow.toml keeps its id");
    let toml: toml::Value = toml::from_str(&new.toml()).unwrap();
    assert_eq!(toml["sync"]["account"].as_str(), Some(identity.as_str()));
}

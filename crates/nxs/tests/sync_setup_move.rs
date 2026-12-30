//! The move of a space nobody else has seen into the person's account (RFC 0012, "When the device
//! already holds an account"; NXS-538): on a machine whose `nxs init` created a space before any
//! sign-in, the setup pairs into the person's account beside the account the device holds, creates
//! the repository space again under the person's account, and writes the new id into
//! `nexus-flow.toml`. A space that holds more than `nxs init` wrote is not moved, and the setup
//! stops with `conflict` as before. `nxs` tells the connect page which of the two it is with
//! `own=fresh` or `own=kept` in the connect URL's fragment.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use common::{block_on, json, options, stdout};
use manufaktio::{FakeHost, Known};
use nexus_flow_facade::Engine;
use setup::{enter, Fresh, Second};

/// The first machine set up, with the browser paired into its account; that account's identity.
fn first_machine(test: &str) -> (Fresh, String) {
    let f = Fresh::new(test);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity.clone());
    (f, identity)
}

/// The value of `key` in the fragment of the connect URL `host` opened first.
fn sent(host: &FakeHost, key: &str) -> Option<String> {
    let opened = host.opened.lock().unwrap();
    let url = url::Url::parse(opened.first()?).ok()?;
    let fragment = url.fragment()?.to_owned();
    url::form_urlencoded::parse(fragment.as_bytes())
        .find(|(k, _)| k == key)
        .map(|(_, v)| v.into_owned())
}

/// The repository space `nexus-flow.toml` names on `second`.
fn named(second: &Second) -> String {
    let toml: toml::Value = toml::from_str(&second.toml()).unwrap();
    toml["space"]["repository"].as_str().unwrap().to_owned()
}

#[test]
fn a_fresh_space_moves_into_the_person_s_account() {
    let (f, identity) = first_machine("setup-move");
    let second = f.second_with_init("repo2");
    let old = named(&second);

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(sent(&second.host, "own").as_deref(), Some("fresh"));
    let printed = json(&out);
    let setup = &printed["setup"];
    assert_eq!(setup["account"], "pair", "{printed}");
    assert_eq!(setup["joined"], "nxs", "{printed}");
    let new = named(&second);
    assert_ne!(new, old, "nexus-flow.toml names the space created again");
    assert_eq!(
        setup["rehomed"],
        serde_json::json!([{ "old": old, "new": new }]),
        "{printed}"
    );
    assert!(
        said.contains("Space repo2 moved into your account"),
        "{said}"
    );
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined.as_deref(), Some(identity.as_str()));
    let members = second.nxs(&["member", "list", "--json"]);
    assert_eq!(members.code, 0, "{}", stdout(&members));
    assert!(
        stdout(&members).matches("\"role\":\"owner\"").count() >= 2,
        "the account's other devices hold the moved space with the device's role: {}",
        stdout(&members)
    );
    let parts = second.nxs(&["factory", "list", "--json"]);
    assert_eq!(parts.code, 0, "{}", stdout(&parts));
    assert!(
        stdout(&parts).contains("\"role:pm\""),
        "the moved space's factory space holds the shipped defaults: {}",
        stdout(&parts)
    );
}

/// A setup whose wait for the account's other devices runs out still ends set up, and says when
/// they get their role (NXS-672): a wait of zero looks not at all.
#[test]
fn a_moved_space_the_other_devices_did_not_reach_in_time_still_ends_set_up() {
    let (f, _) = first_machine("setup-move-late");
    let second = f.second_with_init("repo2");
    *second.host.account_devices_wait.lock().unwrap() = Some(std::time::Duration::ZERO);

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(json(&out)["setup"]["joined"], "nxs", "{}", stdout(&out));
    assert!(
        said.contains(
            "Your account's other devices get their role in this space when they next sync"
        ),
        "{said}"
    );
    assert!(
        said.contains("Space repo2 moved into your account"),
        "{said}"
    );
}

#[test]
fn a_space_with_more_than_init_wrote_stays_and_the_setup_refuses() {
    let (f, _) = first_machine("setup-move-kept");
    let second = f.second_with_init("repo2");
    let ticket = second.nxs(&[
        "ticket",
        "create",
        "--type",
        "chore",
        "--title",
        "Written before the sign-in",
        "--description",
        "Only on this machine",
    ]);
    assert_eq!(ticket.code, 0, "{}", stdout(&ticket));
    let old = named(&second);

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(
        json(&out)["error"]["kind"],
        "conflict",
        "{}\n{said}",
        stdout(&out)
    );
    assert_eq!(sent(&second.host, "own").as_deref(), Some("kept"));
    assert_eq!(
        named(&second),
        old,
        "nexus-flow.toml names the space it named"
    );
    assert!(!said.contains("moved into your account"), "{said}");
}

#[test]
fn the_connect_url_says_own_fresh_for_a_space_only_init_wrote() {
    let f = Fresh::new("setup-own-fresh");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(sent(&f.host, "own").as_deref(), Some("fresh"));
}

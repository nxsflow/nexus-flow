//! Leg 2 of the sync setup when the browser is a device of the person's account and `nxs` joins it
//! (RFC 0012, "Leg 2: the pairing", `join=nxs`; NXS-536): on a second machine that holds no
//! account, the backend names the person's account (`pair`). `nxs` opens its database for pairing
//! and sends the browser back to the connect page with its invitation and `join=nxs`. The page, a
//! device of the account, sends its own account's identity to the loopback's `/pair`; `nxs` goes
//! on only when it is the backend's, waits for an answer from that account through the relay,
//! sends the page on with `step=go`, and the page pairs it with no click. `nxs` then writes its own
//! role records, copying the role another device of the account holds, and syncs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh};

/// The first machine set up, with the browser paired into its account; that account's identity.
fn first_machine(test: &str) -> (Fresh, String) {
    let f = Fresh::new(test);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    (f, identity)
}

/// A person who answers yes once nxs asks whether the trusted device confirmed the words.
fn confirming(question: &str) -> String {
    match question.contains("confirm these words") {
        true => "y".to_owned(),
        false => String::new(),
    }
}

#[test]
fn a_second_machine_joins_the_account_the_browser_holds_with_no_click() {
    let (f, identity) = first_machine("setup-nxs-joins");
    f.fake.state.lock().unwrap().known = Known::Identity(identity.clone());
    let second = f.second();

    // The person confirms the account on their trusted device (NXS-540).
    let (out, said) = second.in_terminal(&["sync", "--json"], &confirming);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    let setup = &printed["setup"];
    assert_eq!(setup["account"], "pair", "{printed}");
    assert_eq!(setup["joined"], "nxs", "{printed}");
    assert_eq!(setup["account_identity"], identity.as_str(), "{printed}");
    assert_eq!(*second.host.browser_paired.lock().unwrap(), Some(Ok(())));
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined.as_deref(), Some(identity.as_str()));
    assert!(
        printed["member"].is_string(),
        "the repository space synced: {printed}"
    );
    let members = second.nxs(&["member", "list", "--json"]);
    assert_eq!(members.code, 0, "{}", stdout(&members));
    assert_eq!(
        stdout(&members).matches("\"role\":\"owner\"").count(),
        3,
        "the second machine wrote its own record with the account's role: {}",
        stdout(&members)
    );
}

#[test]
fn nxs_joins_no_account_the_backend_names_when_the_page_s_device_holds_another() {
    let (f, _) = first_machine("setup-nxs-other");
    f.fake.state.lock().unwrap().known = Known::Identity("ab".repeat(32));
    let second = f.second();

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(
        json(&out)["error"]["kind"],
        "conflict",
        "{}\n{said}",
        stdout(&out)
    );
    assert_eq!(*second.host.browser_paired.lock().unwrap(), None);
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "nxs joined an account");
}

#[test]
fn neither_being_a_device_yet_is_refused_at_once_and_pairs_nothing() {
    // RFC 0012, "Neither is a device yet" (`join=both`): not built in this ticket; nxs says so
    // at once instead of waiting out the run.
    let (f, identity) = first_machine("setup-nxs-both");
    f.fake.state.lock().unwrap().known = Known::Identity(identity);
    let second = f.second();
    second
        .host
        .no_device
        .store(true, std::sync::atomic::Ordering::SeqCst);
    let started = std::time::Instant::now();

    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(
        json(&out)["error"]["kind"],
        "validation",
        "{}\n{said}",
        stdout(&out)
    );
    let msg = json(&out)["error"]["msg"]
        .as_str()
        .unwrap_or_default()
        .to_owned();
    assert!(msg.contains("neither"), "{msg}");
    assert!(started.elapsed() < std::time::Duration::from_secs(60));
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "nxs joined an account");
}

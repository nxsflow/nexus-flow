//! Leg 2 of the sync setup when neither the browser nor `nxs` is a device of the person's account
//! yet (RFC 0012, "Leg 2: the pairing", "Neither is a device yet", `join=both`; NXS-573): the
//! backend names the person's account (`pair`), `nxs` sends the page its invitation with
//! `join=nxs`, and the page, no device of the account either, hands over its own invitation
//! instead of its account. `nxs` keeps that hand-off open, waits for the account as RFC 0001's
//! "Signing in on a new machine" does, with its invitation shown in the terminal for a device of
//! the account to pair, and once its own pairing completed pairs the browser through the relay and
//! only then answers the page. A pairing of its own that ends without completing ends the run with
//! that pairing's code, answers the page with a failure, and pairs the browser into nothing.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use common::{block_on, json, options, stdout};
use manufaktio::{Fetch, Known};
use nexus_flow_facade::testing::pairing::AccountDevice;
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
    (f, identity)
}

/// A second machine of the person whose browser is no device of the account yet, and whose page
/// hands over with `fetch`.
fn neither_a_device(f: &Fresh, identity: &str) -> Second {
    f.fake.state.lock().unwrap().known = Known::Identity(identity.to_owned());
    let second = f.second();
    second
        .host
        .no_device
        .store(true, std::sync::atomic::Ordering::SeqCst);
    *second.host.fetch.lock().unwrap() = Some(Fetch::default());
    second
}

/// The invitation `nxs` shows in the terminal for a device of the account to pair.
fn shown_invitation(said: &str) -> Option<String> {
    let at = said.find("ncdb-invite-")?;
    let invitation: String = said[at..]
        .chars()
        .take_while(|c| !c.is_whitespace() && *c != '\x1b')
        .collect();
    Some(invitation)
}

/// What became of the browser's wait, waited for within a bound: the fake page records it once
/// `nxs` answered its hand-off, which can be after `nxs` returned (NXS-581).
fn browser_outcome(second: &Second) -> Option<Result<(), String>> {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let paired = second.host.browser_paired.lock().unwrap().clone();
        if paired.is_some() || Instant::now() >= until {
            return paired;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

/// The loopback's answers to the page's `fetch`, once there is one, waited for within a bound as
/// [`browser_outcome`] is.
fn answers(second: &Second) -> Vec<manufaktio::Fetched> {
    let until = Instant::now() + Duration::from_secs(30);
    loop {
        let fetched = second.host.fetched.lock().unwrap().clone();
        if !fetched.is_empty() || Instant::now() >= until {
            return fetched;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn neither_being_a_device_yet_pairs_nxs_first_and_then_the_browser() {
    let (f, identity) = first_machine("setup-both-pairs");
    let second = neither_a_device(&f, &identity);
    let (folder, url) = f.host.browser.lock().unwrap().clone().unwrap();
    // A device of the account, here the first machine's browser, pairs the invitation `nxs`
    // shows, as a phone app of the account does when it scans it.
    let scanned: Mutex<Option<JoinHandle<Result<(), String>>>> = Mutex::new(None);
    let person = |said: &str| {
        if let Some(invitation) = shown_invitation(said) {
            let (folder, url) = (folder.clone(), url.clone());
            *scanned.lock().unwrap() = Some(thread::spawn(move || {
                block_on(AccountDevice::open(&folder, &url)).pair(&invitation)
            }));
        }
        String::new()
    };

    let (out, said) = second.in_terminal(&["sync", "--json"], &person);

    let scan = scanned.lock().unwrap().take();
    let scan = scan
        .expect("nxs showed its invitation in the terminal")
        .join();
    assert_eq!(scan.unwrap(), Ok(()));
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let printed = json(&out);
    let setup = &printed["setup"];
    assert_eq!(setup["account"], "pair", "{printed}");
    assert_eq!(setup["joined"], "both", "{printed}");
    assert_eq!(setup["account_identity"], identity.as_str(), "{printed}");
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined.as_deref(), Some(identity.as_str()));
    assert_eq!(browser_outcome(&second), Some(Ok(())));
    let answers = answers(&second);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 200, "{answers:?}");
    let members = second.nxs(&["member", "list", "--json"]);
    assert_eq!(members.code, 0, "{}", stdout(&members));
    assert_eq!(
        stdout(&members).matches("\"role\":\"owner\"").count(),
        4,
        "nxs wrote its own record and the browser's, with the account's role: {}",
        stdout(&members)
    );
}

#[test]
fn a_pairing_the_person_stops_ends_the_run_with_its_code_and_pairs_the_browser_into_nothing() {
    let (f, identity) = first_machine("setup-both-stopped");
    let second = neither_a_device(&f, &identity);
    let shown = Arc::new(Mutex::new(false));
    let person = |said: &str| {
        if shown_invitation(said).is_some() {
            *shown.lock().unwrap() = true;
            // Ctrl-C, read as a key while the terminal is raw.
            return "\x03".to_owned();
        }
        String::new()
    };

    let (out, said) = second.in_terminal(&["sync", "--json"], &person);

    assert!(*shown.lock().unwrap(), "nxs showed no invitation:\n{said}");
    assert_eq!(
        json(&out)["error"]["kind"],
        "pairing_expired",
        "{}\n{said}",
        stdout(&out)
    );
    let answers = answers(&second);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 502, "{answers:?}");
    assert_eq!(*second.host.browser_paired.lock().unwrap(), None);
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "nxs joined an account");
}

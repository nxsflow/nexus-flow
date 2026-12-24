//! Leg 2 of the sync setup when neither the browser nor `nxs` is a device of the person's account
//! yet (RFC 0012, "Leg 2: the pairing", "Neither is a device yet", `join=both`; NXS-573): the
//! backend names the person's account (`pair`), `nxs` sends the page its invitation with
//! `join=nxs`, and the page, no device of the account either, hands over its own invitation
//! instead of its account. `nxs` keeps that hand-off open and asks the account to pair it through
//! the account's pairing mailbox; once a device of the account challenged it (`nxs member
//! requests`), it shows its two words at the positions drawn there, which the person types on that
//! device (NoCentralDB 0.7, NXS-578). Once its own pairing completed it pairs the
//! browser through the relay and only then answers the page. A pairing of its own that lapses, is
//! declined or is stopped ends the run with that pairing's code, answers the page with a failure,
//! and pairs the browser into nothing.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::collections::BTreeMap;
use std::sync::{mpsc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use common::{block_on, json, options, stdout};
use manufaktio::{Fetch, Fetched, Known};
use nexus_flow_facade::testing::pairing::AccountDevice;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh, Second};

/// The line that tells the person what to do on a device of the account.
const ASKED: &str =
    "Your account already has devices. On one of them, run nxs member requests and answer this machine's request.";

/// The line before the two words `nxs` shows once its request was challenged.
const SHOWN: &str = "Type these two words there";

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

/// The words `nxs` shows, by their position, as the person reads them: each word follows its
/// position, counted from 1.
fn shown_words(said: &str) -> BTreeMap<usize, String> {
    let tokens: Vec<&str> = said.split_whitespace().collect();
    tokens
        .windows(2)
        .filter_map(|pair| {
            let position: usize = pair[0].parse().ok()?;
            let word = pair[1];
            let is_word = !word.is_empty() && word.chars().all(|c| c.is_ascii_alphabetic());
            ((1..=32).contains(&position) && is_word).then(|| (position, word.to_owned()))
        })
        .collect()
}

/// Where the first machine's browser keeps its database, a device of the account, and the relay
/// URL it syncs through.
fn device_of_the_account(f: &Fresh) -> (std::path::PathBuf, String) {
    f.host.browser.lock().unwrap().clone().unwrap()
}

/// The loopback's answers to the page's `fetch`, read once the page's thread ended, which may be
/// after `nxs` returned (NXS-581).
fn answers(second: &Second) -> Vec<Fetched> {
    second.host.fetched()
}

#[test]
fn neither_being_a_device_yet_pairs_nxs_first_by_two_typed_words_and_then_the_browser() {
    let (f, identity) = first_machine("setup-both-pairs");
    let second = neither_a_device(&f, &identity);
    let (folder, url) = device_of_the_account(&f);
    // A device of the account challenges nxs's request, and accepts it with the two words nxs
    // then shows, read from nxs's screen, as the person types them into nxs member requests.
    let accepted: Mutex<Option<JoinHandle<Result<(), String>>>> = Mutex::new(None);
    let (typed, words) = mpsc::channel::<BTreeMap<usize, String>>();
    let words = Mutex::new(Some(words));
    let person = |said: &str| {
        if said.contains(ASKED) {
            let (folder, url) = (folder.clone(), url.clone());
            let words = words.lock().unwrap().take().expect("asked once");
            *accepted.lock().unwrap() = Some(thread::spawn(move || {
                let device = block_on(AccountDevice::open(&folder, &url));
                let challenged = device.challenge()?;
                let shown = words.recv().map_err(|e| e.to_string())?;
                let [first, second] = challenged.positions();
                challenged.accept([&shown[&first], &shown[&second]])
            }));
        }
        if said.contains(SHOWN) {
            let shown = shown_words(said.rsplit(SHOWN).next().unwrap_or_default());
            assert_eq!(shown.len(), 2, "{said}");
            typed.send(shown).unwrap();
        }
        String::new()
    };

    let (out, said) = second.in_terminal(&["sync", "--json"], &person);

    let accepted = accepted.lock().unwrap().take();
    let accepted = accepted
        .expect("nxs asked for the words on a device of the account")
        .join();
    assert_eq!(accepted.unwrap(), Ok(()));
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(said.contains("lapses at"), "{said}");
    let printed = json(&out);
    let setup = &printed["setup"];
    assert_eq!(setup["account"], "pair", "{printed}");
    assert_eq!(setup["joined"], "both", "{printed}");
    assert_eq!(setup["way"], "words", "{printed}");
    assert_eq!(setup["account_identity"], identity.as_str(), "{printed}");
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined.as_deref(), Some(identity.as_str()));
    assert_eq!(
        second.host.browser_paired_within(Duration::from_secs(30)),
        Some(Ok(()))
    );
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
fn a_request_declined_on_a_device_of_the_account_ends_the_run_with_its_code() {
    let (f, identity) = first_machine("setup-both-declined");
    let second = neither_a_device(&f, &identity);
    let (folder, url) = device_of_the_account(&f);
    let declined: Mutex<Option<JoinHandle<Result<(), String>>>> = Mutex::new(None);
    let person = |said: &str| {
        if said.contains(ASKED) {
            let (folder, url) = (folder.clone(), url.clone());
            *declined.lock().unwrap() = Some(thread::spawn(move || {
                block_on(AccountDevice::open(&folder, &url)).decline()
            }));
        }
        String::new()
    };

    let (out, said) = second.in_terminal(&["sync", "--json"], &person);

    let declined = declined.lock().unwrap().take();
    assert_eq!(declined.expect("nxs asked").join().unwrap(), Ok(()));
    assert_eq!(
        json(&out)["error"]["kind"],
        "pairing_declined",
        "{}\n{said}",
        stdout(&out)
    );
    let answers = answers(&second);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 502, "{answers:?}");
    assert_eq!(second.host.browser_paired(), None);
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "nxs joined an account");
}

#[test]
fn a_pairing_the_person_stops_ends_the_run_with_its_code_and_pairs_the_browser_into_nothing() {
    let (f, identity) = first_machine("setup-both-stopped");
    let second = neither_a_device(&f, &identity);
    let shown = Mutex::new(false);
    let person = |said: &str| {
        if said.contains(ASKED) {
            *shown.lock().unwrap() = true;
            // Ctrl-C, read as a key while the terminal is raw.
            return "\x03".to_owned();
        }
        String::new()
    };

    let (out, said) = second.in_terminal(&["sync", "--json"], &person);

    assert!(*shown.lock().unwrap(), "nxs asked for no words:\n{said}");
    assert_eq!(
        json(&out)["error"]["kind"],
        "pairing_expired",
        "{}\n{said}",
        stdout(&out)
    );
    let answers = answers(&second);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 502, "{answers:?}");
    assert_eq!(second.host.browser_paired(), None);
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "nxs joined an account");
}

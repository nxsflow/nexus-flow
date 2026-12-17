//! Confirming the account after pairing (NXS-540): when `nxs sync`'s setup paired this machine
//! into the account manufakt.io's backend named (`join=nxs`), nxs draws three distinct positions
//! of the account fingerprint and shows each with its word, for the person to type on a device
//! they already use. In a terminal it then asks whether that device confirmed them: `y` goes on,
//! `n` or an aborted prompt leaves the account. Without a terminal the check stays pending, the
//! device does not sync, and `nxs account confirm --yes` or `--no` answers it.
//!
//! Every account and word here is generated for the test.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::cell::RefCell;

use common::{block_on, json, options, stdout};
use manufaktio::Known;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh};

/// The first machine set up, with the browser paired into its account; that account's
/// fingerprint words.
fn first_machine(test: &str) -> (Fresh, Vec<String>) {
    let f = Fresh::new(test);
    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let identity = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    f.fake.state.lock().unwrap().known = Known::Identity(identity);
    let engine = block_on(Engine::open_with(&f.repo, options(&f.base.join("data")))).unwrap();
    let words = engine.account_fingerprint_words().unwrap();
    (f, words)
}

/// The stage the first machine wrote into `nexus-flow.toml`.
fn stage(f: &Fresh) -> String {
    let toml = f.toml();
    let line = toml
        .lines()
        .find(|l| l.trim_start().starts_with("stage"))
        .expect("a stage");
    line.split('"').nth(1).unwrap().to_owned()
}

/// The `word <n>: <word>` lines nxs showed, in order.
fn shown(said: &str) -> Vec<(usize, String)> {
    said.lines()
        .filter_map(|l| {
            let rest = l.trim().strip_prefix("word ")?;
            let (position, word) = rest.split_once(':')?;
            Some((position.trim().parse().ok()?, word.trim().to_owned()))
        })
        .collect()
}

/// Checks that `shown` are three distinct positions in 1 to 32, each with the account's word.
fn three_of(shown: &[(usize, String)], words: &[String]) {
    assert_eq!(shown.len(), 3, "{shown:?}");
    let mut positions: Vec<usize> = shown.iter().map(|(p, _)| *p).collect();
    positions.sort_unstable();
    positions.dedup();
    assert_eq!(positions.len(), 3, "distinct positions: {shown:?}");
    for (position, word) in shown {
        assert!((1..=32).contains(position), "{shown:?}");
        assert_eq!(word, &words[position - 1], "{shown:?}");
    }
}

/// A person who answers `answer` once nxs asks whether the trusted device confirmed the words,
/// and keeps what nxs showed.
fn answering<'a>(answer: &'a str, said: &'a RefCell<String>) -> impl Fn(&str) -> String + 'a {
    move |question| {
        said.borrow_mut().push_str(question);
        match question.contains("confirm these words") {
            true => answer.to_owned(),
            false => String::new(),
        }
    }
}

#[test]
fn in_a_terminal_a_yes_after_the_three_words_goes_on_and_syncs() {
    let (f, words) = first_machine("check-yes");
    let second = f.second();
    let said = RefCell::new(String::new());

    let (out, _) = second.in_terminal(&["sync", "--json"], &answering("y", &said));

    let said = said.into_inner();
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    three_of(&shown(&said), &words);
    let printed = json(&out);
    assert_eq!(printed["setup"]["joined"], "nxs", "{printed}");
    assert_eq!(
        printed["setup"]["account_check"]["state"], "confirmed",
        "{printed}"
    );
    assert!(printed["member"].is_string(), "it synced: {printed}");
}

#[test]
fn in_a_terminal_a_no_leaves_the_account_and_says_so() {
    let (f, _) = first_machine("check-no");
    let second = f.second();
    let said = RefCell::new(String::new());

    let (out, _) = second.in_terminal(&["sync", "--json"], &answering("n", &said));

    let printed = json(&out);
    assert_eq!(
        printed["error"]["kind"], "account_not_confirmed",
        "{printed}"
    );
    let msg = printed["error"]["msg"].as_str().unwrap_or_default();
    assert!(msg.contains("left"), "{msg}");
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "the machine still holds the account");
}

#[test]
fn an_aborted_prompt_leaves_the_account_and_says_how_to_start_over() {
    let (f, _) = first_machine("check-abort");
    let second = f.second();

    // The person answers nothing, and the input ends.
    let (out, said) = second.in_terminal(&["sync", "--json"], &enter);

    let printed = json(&out);
    assert_eq!(
        printed["error"]["kind"], "account_not_confirmed",
        "{printed}\n{said}"
    );
    let msg = printed["error"]["msg"].as_str().unwrap_or_default();
    assert!(msg.contains("nxs sync"), "{msg}");
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "the machine still holds the account");
}

#[test]
fn without_a_terminal_the_check_is_pending_and_the_device_does_not_sync_until_a_yes() {
    let (f, words) = first_machine("check-pending-yes");
    let second = f.second();

    let out = second.nxs(&["sync", "--stage", &stage(&f), "--json"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let printed = json(&out);
    let check = &printed["setup"]["account_check"];
    assert_eq!(check["state"], "pending", "{printed}");
    let pending: Vec<(usize, String)> = check["words"]
        .as_array()
        .unwrap()
        .iter()
        .map(|w| {
            (
                w["position"].as_u64().unwrap() as usize,
                w["word"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    three_of(&pending, &words);
    assert!(printed["member"].is_null(), "it synced: {printed}");

    let refused = second.nxs(&["sync", "--json"]);
    assert_eq!(
        json(&refused)["error"]["kind"],
        "account_not_confirmed",
        "{}",
        stdout(&refused)
    );

    let confirmed = second.nxs(&["account", "confirm", "--yes", "--json"]);
    assert_eq!(confirmed.code, 0, "{}", stdout(&confirmed));
    assert_eq!(json(&confirmed)["account_check"], "confirmed");
    let synced = second.nxs(&["sync", "--json"]);
    assert_eq!(synced.code, 0, "{}", stdout(&synced));
    assert!(json(&synced)["member"].is_string(), "{}", stdout(&synced));
}

#[test]
fn without_a_terminal_a_no_leaves_the_account() {
    let (f, _) = first_machine("check-pending-no");
    let second = f.second();
    let out = second.nxs(&["sync", "--stage", &stage(&f), "--json"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));

    let left = second.nxs(&["account", "confirm", "--no", "--json"]);

    assert_eq!(
        json(&left)["error"]["kind"],
        "account_not_confirmed",
        "{}",
        stdout(&left)
    );
    let joined = block_on(Engine::device_account_with(options(&second.data))).unwrap();
    assert_eq!(joined, None, "the machine still holds the account");
}

#[test]
fn a_device_with_no_pending_check_has_nothing_to_confirm() {
    let (f, _) = first_machine("check-nothing");

    let out = f.nxs(&["account", "confirm", "--yes", "--json"]);

    assert_eq!(json(&out)["error"]["kind"], "not_found", "{}", stdout(&out));
}

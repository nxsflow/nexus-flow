//! `nxs account confirm-session` (NXS-575): on a device of the person's account, the check that an
//! agent session joined that account. Once paired, the session shows its account's fingerprint
//! words, numbered; this command draws three distinct positions at random at that moment, asks the
//! person to type the session's words at those positions, and compares them with its own account.
//! A match prints `{"state": "confirmed"}`; a mismatch is `account_not_confirmed` and tells the
//! person to stop the session and remove it from the account. Nothing reports back over the
//! account, and only a person at a terminal answers: without one, or with `--json`, it is
//! `terminal_required`.

mod common;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;
use std::path::{Path, PathBuf};

use common::{block_on, json, nxs, options, scratch, stderr, stdout};
use nexus_flow_facade::Engine;
use nxs::{Outcome, Terminal};
use terminal::Person;

/// A device of an account with a repository space.
struct Device {
    base: PathBuf,
    repo: PathBuf,
}

impl Device {
    fn new(test: &str) -> Device {
        let base = scratch(test);
        let repo = base.join("repo");
        let init = nxs(&base, &repo, &["init"]);
        assert_eq!(init.code, 0, "{}", stdout(&init));
        Device { base, repo }
    }

    /// The 32 fingerprint words of the device's account, in order.
    fn words(&self) -> Vec<String> {
        account_words(&self.base, &self.repo)
    }

    /// Runs `nxs <args>` in a terminal, where `person` answers each question.
    fn in_terminal(&self, args: &[&str], person: Person<'_>) -> (Outcome, String) {
        let data = self.base.join("data");
        terminal::in_terminal(person, |stdin, out| {
            let argv = std::iter::once("nxs").chain(args.iter().copied());
            let terminal = Terminal::new(true, Some(100), |_| None);
            nxs::run_in_with_io(
                terminal,
                argv,
                &self.repo,
                || Ok(options(&data)),
                stdin,
                out,
            )
        })
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

fn account_words(base: &Path, repo: &Path) -> Vec<String> {
    let engine = block_on(Engine::open_with(repo, options(&base.join("data")))).unwrap();
    engine.account_fingerprint_words().expect("an account")
}

/// The three positions a question "Type word <a>, word <b> and word <c> …" asks for.
fn positions(question: &str) -> [usize; 3] {
    let after = question.rsplit("Type word ").next().expect("a question");
    let numbers: Vec<usize> = after
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(3)
        .map(|s| s.parse().unwrap())
        .collect();
    [numbers[0], numbers[1], numbers[2]]
}

/// A person who types the words of `words` at the positions asked for.
fn typing(words: &[String]) -> impl Fn(&str) -> String + '_ {
    move |question| {
        positions(question)
            .iter()
            .map(|p| words[p - 1].clone())
            .collect::<Vec<_>>()
            .join(" ")
    }
}

fn error(out: &Outcome) -> serde_json::Value {
    assert_eq!(out.code, 1, "{}", stdout(out));
    json(out)["error"].clone()
}

#[test]
fn typing_the_sessions_words_of_the_same_account_confirms_it() {
    let device = Device::new("account-confirm-session-match");
    let words = device.words();

    let person = typing(&words);
    let (outcome, questions) = device.in_terminal(&["account", "confirm-session"], &person);

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    let [a, b, c] = positions(&questions);
    assert!(
        [a, b, c].iter().all(|p| (1..=32).contains(p)) && a != b && a != c && b != c,
        "{questions}"
    );
    for word in &words {
        assert!(
            !questions.contains(&format!(" {word} ")),
            "the device never shows a word: {questions}"
        );
    }
    assert!(
        stdout(&outcome).contains("confirmed"),
        "{}",
        stdout(&outcome)
    );
}

#[test]
fn the_positions_are_drawn_anew_for_every_check() {
    let device = Device::new("account-confirm-session-anew");
    let words = device.words();
    let person = typing(&words);

    let drawn: std::collections::HashSet<[usize; 3]> = (0..6)
        .map(|_| {
            let (outcome, questions) = device.in_terminal(&["account", "confirm-session"], &person);
            assert_eq!(outcome.code, 0, "{}", stderr(&outcome));
            positions(&questions)
        })
        .collect();

    assert!(drawn.len() > 1, "the same positions every time: {drawn:?}");
}

#[test]
fn the_words_of_another_account_are_not_confirmed_and_say_to_stop_and_remove_the_session() {
    let device = Device::new("account-confirm-session-mismatch");
    let other = Device::new("account-confirm-session-mismatch-other");
    let words = other.words();
    assert_ne!(words, device.words(), "two accounts");

    let person = typing(&words);
    let (outcome, _) = device.in_terminal(&["account", "confirm-session"], &person);

    assert_eq!(outcome.code, 1, "{}", stdout(&outcome));
    let message = stderr(&outcome);
    assert!(message.contains("account_not_confirmed"), "{message}");
    assert!(message.contains("stop the session"), "{message}");
    assert!(message.contains("nxs member remove"), "{message}");
    for word in &words {
        assert!(!message.contains(word.as_str()), "never a word: {message}");
    }
}

#[test]
fn fewer_than_three_words_confirm_nothing() {
    let device = Device::new("account-confirm-session-two");
    let words = device.words();

    let person = |question: &str| {
        let [a, b, _] = positions(question);
        format!("{} {}", words[a - 1], words[b - 1])
    };
    let (outcome, _) = device.in_terminal(&["account", "confirm-session"], &person);

    assert_eq!(outcome.code, 1, "{}", stdout(&outcome));
    let message = stderr(&outcome);
    assert!(message.contains("validation"), "{message}");
    assert!(
        !stdout(&outcome).contains("confirmed"),
        "{}",
        stdout(&outcome)
    );
}

#[test]
fn without_a_terminal_or_with_json_it_is_terminal_required() {
    let device = Device::new("account-confirm-session-terminal");
    let words = device.words();

    let piped = nxs(&device.base, &device.repo, &["account", "confirm-session"]);
    let person = typing(&words);
    let (with_json, questions) =
        device.in_terminal(&["--json", "account", "confirm-session"], &person);

    assert_eq!(error(&piped)["kind"], "terminal_required");
    assert_eq!(error(&with_json)["kind"], "terminal_required");
    assert!(questions.is_empty(), "{questions}");
}

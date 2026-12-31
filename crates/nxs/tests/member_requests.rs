//! `nxs member requests [--decline]` (RFC 0001, "Pairing through the relay"; RFC 0011, "The
//! person accepts"): on a device of the account, the one command that shows and answers the
//! account's pairing requests, a new device's and a pm session's alike. Without a terminal, or
//! with `--json`, it lists the open requests as a JSON array of `{kind, member, posted_at,
//! until}`; accepting and declining need a terminal and refuse with `terminal_required` otherwise.
//! In a terminal it challenges a request on Enter, asks for the two words the asking side then
//! shows, pairs the member once both match, and prints `{member, kind, state}`; a wrong word names
//! its position and the tries left and asks again, and the third wrong pair declines the request
//! (NoCentralDB 0.7, NXS-578). Where the working tree has pm's role file, a pm session is accepted
//! into its spaces on the same accept, as `nxs member add --role pm` adds it, with its records, and
//! the answered line names the spaces (RFC 0011, "pm joins its spaces"; NoCentralDB NOC-1004).
//!
//! The requests go through NoCentralDB's in-process test relay, posted by the store's test
//! helper, since nexus-flow's own asking side comes with later tickets.

mod common;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;
use std::path::PathBuf;

use common::{block_on, json, nxs, options, scratch, stderr, stdout};
use nexus_flow_facade::testing::pairing::Asking;
use nexus_flow_facade::testing::relay::Relay;
use nxs::{Outcome, Terminal};
use terminal::{typing, Person};

/// A device of an account with a repository space, syncing through a test relay that allows it.
struct Device {
    base: PathBuf,
    repo: PathBuf,
    relay: Relay,
    identity: String,
}

impl Device {
    fn new(test: &str) -> Device {
        let base = scratch(test);
        let repo = base.join("repo");
        ok(nxs(&base, &repo, &["init"]));
        let setup = options(&base.join("data"));
        let relay = block_on(Relay::allowing(&setup.data, setup.keys));
        ok(nxs(
            &base,
            &repo,
            &["sync", "--relay", &relay.url(), "--timeout", "30"],
        ));
        let identity = ok(nxs(&base, &repo, &["account", "identity"]))["account_identity"]
            .as_str()
            .unwrap()
            .to_owned();
        let device = Device {
            base,
            repo,
            relay,
            identity,
        };
        // Following the requests once puts the account's mailbox record at the relay.
        assert_eq!(device.list(), serde_json::json!([]));
        device
    }

    fn nxs(&self, args: &[&str]) -> Outcome {
        nxs(&self.base, &self.repo, args)
    }

    fn list(&self) -> serde_json::Value {
        ok(self.nxs(&["member", "requests"]))
    }

    fn agent(&self) -> Asking {
        block_on(Asking::agent(
            &self.folder("pm"),
            &self.relay.url(),
            &self.identity,
        ))
    }

    fn new_device(&self) -> Asking {
        block_on(Asking::device(
            &self.folder("new-device"),
            &self.relay.url(),
            &self.identity,
        ))
    }

    fn folder(&self, name: &str) -> PathBuf {
        let folder = self.base.join(name);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    /// Runs `nxs <args>` in a terminal, where `person` answers each question `nxs` asks, and
    /// returns the outcome with every question asked.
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

fn ok(out: Outcome) -> serde_json::Value {
    assert_eq!(out.code, 0, "{}{}", stdout(&out), stderr(&out));
    json(&out)
}

fn error_kind(out: &Outcome) -> String {
    assert_eq!(out.code, 1, "{}", stdout(out));
    json(out)["error"]["kind"].as_str().unwrap().to_owned()
}

#[test]
fn without_a_terminal_it_lists_the_open_requests_as_json() {
    let device = Device::new("member-requests-list");
    let asking = device.agent();

    let listed = device.list();

    let rows = listed.as_array().expect("an array");
    assert_eq!(rows.len(), 1, "{listed}");
    let row = rows[0].as_object().unwrap();
    let mut keys: Vec<&str> = row.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["kind", "member", "posted_at", "until"]);
    assert_eq!(row["kind"], "agent");
    assert_eq!(row["member"], asking.member());
}

#[test]
fn declining_without_a_terminal_or_with_json_is_terminal_required() {
    let device = Device::new("member-requests-terminal");
    let _asking = device.agent();

    let piped = device.nxs(&["member", "requests", "--decline"]);
    let (json_in_terminal, _) = device
        .in_terminal(&["member", "requests", "--decline", "--json"], &|_| {
            "1".to_owned()
        });

    assert_eq!(error_kind(&piped), "terminal_required");
    assert_eq!(error_kind(&json_in_terminal), "terminal_required");
    assert_eq!(device.list().as_array().unwrap().len(), 1, "still open");
}

#[test]
fn in_a_terminal_typing_the_two_words_pairs_a_session_as_an_agent() {
    let device = Device::new("member-requests-accept-agent");
    let asking = device.agent();

    let person = typing(&asking);
    let (outcome, questions) = device.in_terminal(&["--json", "member", "requests"], &person);
    // `--json` lists: the run above refuses nothing and asks nothing.
    assert!(questions.is_empty(), "{questions}");
    assert_eq!(ok(outcome).as_array().unwrap().len(), 1);

    let (outcome, questions) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    assert!(
        questions.contains("from the session's conversation"),
        "{questions}"
    );
    assert!(questions.contains(&asking.member()), "{questions}");
    for word in asking.challenged().words {
        assert!(
            !questions.contains(&format!(" {word} ")),
            "the screen never shows a word: {questions}"
        );
    }
    let screen = stdout(&outcome);
    assert!(screen.contains("paired"), "{screen}");
    asking.outcome().expect("the session completed its pairing");
    assert_eq!(device.list(), serde_json::json!([]));
}

#[test]
fn in_a_terminal_a_pm_session_is_accepted_into_its_spaces_with_its_role_and_tag() {
    let device = Device::new("member-requests-accept-pm-spaces");
    fs::create_dir_all(device.repo.join("factory/roles")).unwrap();
    fs::write(device.repo.join("factory/roles/pm.md"), "# pm\n").unwrap();
    let config = fs::read_to_string(device.repo.join("nexus-flow.toml")).unwrap();
    let repository = config
        .lines()
        .find_map(|line| line.strip_prefix("repository = "))
        .map(|id| id.trim_matches('"').to_owned())
        .expect("nexus-flow.toml names the repository space");
    let asking = device.agent();

    let person = typing(&asking);
    let (outcome, _) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    let screen = stdout(&outcome);
    let spaces = screen
        .lines()
        .find_map(|line| line.strip_prefix("- spaces "))
        .unwrap_or_else(|| panic!("the answer names the spaces: {screen}"));
    assert!(
        spaces.starts_with(&format!("`{repository}`")),
        "the repository space first: {spaces}"
    );
    assert_eq!(
        spaces.split(", ").count(),
        3,
        "the repository space, the session's ad-hoc space and the repository's factory space, \
         where pm reads (RFC 0013): {spaces}"
    );
    asking.outcome().expect("the session completed its pairing");
    let members = ok(device.nxs(&["member", "list"]));
    let pm = members
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["member"] == asking.member().as_str())
        .unwrap_or_else(|| panic!("pm is a member of the repository space: {members}"));
    assert_eq!(pm["kind"], "agent", "{pm}");
    assert_eq!(pm["role"], "pm", "{pm}");
    assert!(pm["tag"].is_string(), "pm holds a ticket tag: {pm}");
}

#[test]
fn in_a_terminal_a_new_device_is_paired_and_its_member_printed() {
    let device = Device::new("member-requests-accept-device");
    let asking = device.new_device();

    let person = typing(&asking);
    let (outcome, questions) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    assert!(
        questions.contains("from the new device's screen"),
        "{questions}"
    );
    asking
        .outcome()
        .expect("the new device completed its pairing");
    let members = ok(device.nxs(&["member", "list"]));
    assert_eq!(members.as_array().unwrap().len(), 2, "{members}");
}

#[test]
fn in_a_terminal_a_wrong_word_names_its_position_and_the_tries_left_and_asks_again() {
    let device = Device::new("member-requests-wrong");
    let asking = device.agent();

    let tries = std::cell::Cell::new(0);
    let person = |question: &str| {
        if !question.contains("Type word ") {
            return String::new();
        }
        let challenge = asking.challenged();
        tries.set(tries.get() + 1);
        match tries.get() {
            1 => format!("{} notaword", challenge.words[0]),
            _ => challenge.words.join(" "),
        }
    };
    let (outcome, questions) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    let [_, second] = asking.challenged().positions;
    assert!(
        questions.contains(&format!("Word {second} does not match; 2 tries left")),
        "{questions}"
    );
    assert!(!questions.contains("notaword"), "never a word: {questions}");
    asking.outcome().expect("the session completed its pairing");
}

#[test]
fn in_a_terminal_the_third_wrong_pair_of_words_declines_the_request() {
    let device = Device::new("member-requests-third-wrong");
    let asking = device.agent();

    let person = |question: &str| match question.contains("Type word ") {
        true => "not words".to_owned(),
        false => String::new(),
    };
    let (outcome, questions) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 1);
    let message = stderr(&outcome);
    assert!(message.contains("pairing_declined"), "{message}");
    assert!(questions.contains("1 try left"), "{questions}");
    assert_eq!(asking.outcome(), Err("PairingDeclined".to_owned()));
    assert_eq!(device.list(), serde_json::json!([]));
}

#[test]
fn in_a_terminal_a_request_withdrawn_before_its_challenge_says_the_asking_side_withdrew_it() {
    let device = Device::new("member-requests-withdrawn");
    let asking = device.agent();

    // The asking side withdraws while the person reads the request, before pressing Enter.
    let person = |question: &str| {
        if question.contains("Press Enter") {
            asking.withdraw();
            // The device learns of the withdrawal from the relay; give it the moment it takes.
            std::thread::sleep(std::time::Duration::from_millis(500));
        }
        String::new()
    };
    let (outcome, _) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 1, "{}", stdout(&outcome));
    let message = stderr(&outcome);
    assert!(message.contains("pairing_expired"), "{message}");
    assert!(
        message.contains("the asking side withdrew it"),
        "the person reads why the request ended: {message}"
    );
}

#[test]
fn a_lapsed_request_says_it_lapsed_after_ten_minutes() {
    let lapsed = nexus_flow_facade::PairingRequestsError::Lapsed.to_string();
    assert!(lapsed.contains("lapsed after 10 minutes"), "{lapsed}");
}

#[test]
fn in_a_terminal_decline_asks_which_request_and_tells_the_asking_side() {
    let device = Device::new("member-requests-decline");
    let asking = device.agent();

    let (outcome, questions) =
        device.in_terminal(&["member", "requests", "--decline"], &|_| "1".to_owned());

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    assert!(questions.contains(&asking.member()), "{questions}");
    assert!(
        stdout(&outcome).contains("declined"),
        "{}",
        stdout(&outcome)
    );
    assert_eq!(asking.outcome(), Err("PairingDeclined".to_owned()));
    assert_eq!(device.list(), serde_json::json!([]));
}

#[test]
fn a_device_without_a_relay_is_refused_with_conflict() {
    let base = scratch("member-requests-island");
    let repo = base.join("repo");
    ok(nxs(&base, &repo, &["init"]));

    let out = nxs(&base, &repo, &["member", "requests"]);

    assert_eq!(error_kind(&out), "conflict");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_terminal_on_stdout_alone_does_not_answer_when_stdin_is_no_terminal() {
    use std::io::IsTerminal;
    if std::io::stdin().is_terminal() {
        // Run by hand in a terminal: this process's stdin is one, so the case cannot arise.
        return;
    }
    let device = Device::new("member-requests-stdin");
    let _asking = device.agent();
    let terminal = Terminal::new(true, Some(100), |_| None);

    let declined = common::nxs_on(
        terminal,
        &device.base,
        &device.repo,
        &["member", "requests", "--decline"],
    );

    assert_eq!(declined.code, 1);
    assert!(
        stderr(&declined).contains("terminal_required"),
        "{}",
        stderr(&declined)
    );
    assert_eq!(device.list().as_array().unwrap().len(), 1, "still open");
}

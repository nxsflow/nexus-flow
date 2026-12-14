//! `nxs member requests [--decline]` (RFC 0001, "Pairing through the relay"; RFC 0011, "The
//! person accepts"): on a device of the account, the one command that shows and answers the
//! account's pairing requests, a new device's and a pm session's alike. Without a terminal, or
//! with `--json`, it lists the open requests as a JSON array of `{kind, fingerprint, posted_at,
//! until}`, never the fingerprint words; accepting and declining need a terminal and refuse with
//! `terminal_required` otherwise. In a terminal it asks for the two words at the positions the SDK
//! picked, pairs the member once both match, and prints `{member, kind, fingerprint, state}`; a
//! wrong word is `validation`, naming its position, and the request stays open.
//!
//! The requests go through NoCentralDB's in-process test relay, posted by the store's test
//! helper, since nexus-flow's own asking side comes with later tickets.

mod common;

use std::cell::RefCell;
use std::fs;
use std::io::{self, Read, Write};
use std::path::PathBuf;
use std::rc::Rc;

use common::{block_on, json, nxs, options, scratch, stderr, stdout};
use nexus_flow_facade::testing::pairing::Asking;
use nexus_flow_facade::testing::relay::Relay;
use nxs::{Outcome, Terminal};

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
        let asked = Rc::new(RefCell::new(Vec::new()));
        let mut out = Shared(Rc::clone(&asked));
        let mut stdin = Answers {
            asked: Rc::clone(&asked),
            answered: 0,
            pending: Vec::new(),
            person,
        };
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        let terminal = Terminal::new(true, Some(100), |_| None);
        let outcome = nxs::run_in_with_io(
            terminal,
            argv,
            &self.repo,
            || Ok(options(&data)),
            &mut stdin,
            &mut out,
        );
        let questions = String::from_utf8_lossy(&asked.borrow()).into_owned();
        (outcome, questions)
    }
}

impl Drop for Device {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// What the person types in answer to the question `nxs` asked last.
type Person<'a> = &'a dyn Fn(&str) -> String;

/// Where `nxs` writes its questions, shared with the person who reads them.
struct Shared(Rc<RefCell<Vec<u8>>>);

impl Write for Shared {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.borrow_mut().extend_from_slice(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// stdin: a line from the person each time `nxs` asked something new.
struct Answers<'a> {
    asked: Rc<RefCell<Vec<u8>>>,
    answered: usize,
    pending: Vec<u8>,
    person: Person<'a>,
}

impl Read for Answers<'_> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if self.pending.is_empty() {
            let asked = self.asked.borrow();
            if asked.len() == self.answered {
                return Ok(0);
            }
            let question = String::from_utf8_lossy(&asked[self.answered..]).into_owned();
            self.answered = asked.len();
            self.pending = format!("{}\n", (self.person)(&question)).into_bytes();
            self.pending.reverse();
        }
        let mut n = 0;
        while n < buf.len() {
            match self.pending.pop() {
                Some(byte) => {
                    buf[n] = byte;
                    n += 1;
                }
                None => break,
            }
        }
        Ok(n)
    }
}

/// The two positions a question "Type word <n> and word <m> …" asks for.
fn positions(question: &str) -> [usize; 2] {
    let after = question.rsplit("Type word ").next().expect("a question");
    let numbers: Vec<usize> = after
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .take(2)
        .map(|s| s.parse().unwrap())
        .collect();
    [numbers[0], numbers[1]]
}

/// A person who types the words `asking` shows at the positions asked for.
fn typing(asking: &Asking) -> impl Fn(&str) -> String + '_ {
    move |question| {
        let [first, second] = positions(question);
        format!("{} {}", asking.word(first), asking.word(second))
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
fn without_a_terminal_it_lists_the_open_requests_as_json_without_the_words() {
    let device = Device::new("member-requests-list");
    let asking = device.agent();

    let listed = device.list();

    let rows = listed.as_array().expect("an array");
    assert_eq!(rows.len(), 1, "{listed}");
    let row = rows[0].as_object().unwrap();
    let mut keys: Vec<&str> = row.keys().map(String::as_str).collect();
    keys.sort_unstable();
    assert_eq!(keys, ["fingerprint", "kind", "posted_at", "until"]);
    assert_eq!(row["kind"], "agent");
    assert_eq!(row["fingerprint"], asking.fingerprint());
    let text = listed.to_string();
    for position in 1..=32 {
        assert!(
            !text.contains(asking.word(position)),
            "never a word: {text}"
        );
    }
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
    assert!(questions.contains(&asking.fingerprint()), "{questions}");
    for position in 1..=32 {
        assert!(
            !questions.contains(&format!(" {} ", asking.word(position))),
            "the screen never shows a word: {questions}"
        );
    }
    let screen = stdout(&outcome);
    assert!(screen.contains("paired"), "{screen}");
    asking.outcome().expect("the session completed its pairing");
    assert_eq!(device.list(), serde_json::json!([]));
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
fn in_a_terminal_a_wrong_word_names_its_position_and_the_request_stays_open() {
    let device = Device::new("member-requests-wrong");
    let asking = device.agent();

    let person = |question: &str| {
        let [first, _] = positions(question);
        format!("{} notaword", asking.word(first))
    };
    let (outcome, _) = device.in_terminal(&["member", "requests"], &person);

    assert_eq!(outcome.code, 1);
    let message = stderr(&outcome);
    assert!(message.contains("validation"), "{message}");
    assert!(message.contains("word "), "{message}");
    assert!(!message.contains("notaword"), "never a word: {message}");
    assert_eq!(device.list().as_array().unwrap().len(), 1, "still open");
}

#[test]
fn in_a_terminal_decline_asks_which_request_and_tells_the_asking_side() {
    let device = Device::new("member-requests-decline");
    let asking = device.agent();

    let (outcome, questions) =
        device.in_terminal(&["member", "requests", "--decline"], &|_| "1".to_owned());

    assert_eq!(outcome.code, 0, "{}{}", stdout(&outcome), stderr(&outcome));
    assert!(questions.contains(&asking.fingerprint()), "{questions}");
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

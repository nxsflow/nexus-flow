//! NXS-164: `nxs request watch [--once]` (RFC 0009, "Learning of a request", "Public surfaces this
//! RFC brings"). The command keeps the member's database open, so it syncs while it runs, and
//! prints one JSON line per event `Engine::request_watch` gives: `{change, origin, request,
//! entry}`, with `request` as `nxs request list` prints it and `entry` the thread entry the change
//! wrote, or `null`. It writes each line as the change arrives, and ends once stdout is closed.
//! `--once` exits with status 0 after the first change another member made, once it is printed.
//!
//! The command runs on a thread of its own, writing to a pipe the test reads line by line. The
//! remote changes come from a second device of the account through NoCentralDB's in-process test
//! relay (NXS-228), each device with a data directory of its own.

mod common;

use std::fs;
use std::io::{self, Write};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, RecvTimeoutError, Sender};
use std::thread::{self, JoinHandle};
use std::time::Duration;

use common::{block_on, json, options, scratch, stdout};
use nexus_flow_seam::testing::relay::Relay;
use nexus_flow_seam::{
    init_with, set_relay, Engine, NewRequest, NewTicket, Options, RequestTransition,
};
use nxs_v2::{Outcome, Terminal};
use serde_json::Value;

/// How long a line or a sync against the loopback relay may take before the test fails.
const WAIT: Duration = Duration::from_secs(30);

/// How long the test waits to be sure that no further line comes.
const QUIET: Duration = Duration::from_millis(500);

/// Two repositories of one group, run by the device of `data/`: `infra`, named `central-infra`,
/// which created the coordination space, and `app`, which joined it; a second device of the
/// account, `second/`, and a test relay both devices sync through.
struct Group {
    base: PathBuf,
    _relay: Relay,
}

impl Group {
    fn new(test: &str) -> Group {
        let base = scratch(test);
        let first = options(&base.join("data"));
        let second = options(&base.join("second"));
        for folder in ["infra", "app"] {
            fs::create_dir_all(base.join(folder)).unwrap();
            block_on(init_with(&base.join(folder), first.clone())).unwrap();
        }
        let open =
            |folder: &str| block_on(Engine::open_with(&base.join(folder), first.clone())).unwrap();
        let created = block_on(open("infra").coordination_create(Some("central-infra")))
            .unwrap()
            .coordination;
        block_on(open("app").coordination_join(created, Some("app"))).unwrap();
        let infra = base.join("infra");
        let requested = block_on(Engine::device_join_request_with(&infra, second.clone())).unwrap();
        let paired = block_on(open("infra").device_pair(&requested.invitation)).unwrap();
        block_on(Engine::device_join_complete_with(
            &infra,
            second.clone(),
            &paired.answer,
        ))
        .unwrap();
        let relay = block_on(Relay::allowing(&first.data, first.keys.clone()));
        for setup in [&first, &second] {
            set_relay(setup, &relay.url().parse().unwrap()).unwrap();
        }
        let group = Group {
            base,
            _relay: relay,
        };
        drop(group.synced("data"));
        drop(group.synced("second"));
        group
    }

    fn repo(&self, folder: &str) -> PathBuf {
        self.base.join(folder)
    }

    fn options(&self, data: &str) -> Options {
        options(&self.base.join(data))
    }

    /// Opens `infra` on the device `data` and syncs it.
    fn synced(&self, data: &str) -> Engine {
        let mut engine =
            block_on(Engine::open_with(&self.repo("infra"), self.options(data))).unwrap();
        block_on(engine.sync(Some(WAIT))).unwrap();
        engine
    }

    /// Runs `nxs <args>` in `folder` as the first device.
    fn nxs(&self, folder: &str, args: &[&str]) -> Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        nxs_v2::run(argv, &self.repo(folder), || Ok(options(&data)))
    }

    /// Starts `nxs <args>` in `infra` as the first device, on a thread of its own, its stdout a
    /// pipe that `lines` reads and that closes once `lines` is dropped.
    fn watch(&self, args: &[&str]) -> (Lines, JoinHandle<Outcome>) {
        let (sender, receiver) = mpsc::channel();
        let (closed, closing) = mpsc::channel();
        let data = self.base.join("data");
        let repo = self.repo("infra");
        let argv: Vec<String> = std::iter::once("nxs")
            .chain(args.iter().copied())
            .map(str::to_owned)
            .collect();
        let handle = thread::spawn(move || {
            let mut pipe = Pipe {
                sender,
                closing,
                partial: Vec::new(),
            };
            nxs_v2::run_to(
                Terminal::NONE,
                argv,
                &repo,
                || Ok(options(&data)),
                &mut pipe,
            )
        });
        (
            Lines {
                receiver,
                _closed: closed,
            },
            handle,
        )
    }
}

impl Drop for Group {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// The write end of the pipe the command prints to: it hands on each whole line, and fails once
/// the read end is dropped, as a closed pipe does.
struct Pipe {
    sender: Sender<String>,
    closing: Receiver<()>,
    partial: Vec<u8>,
}

impl Write for Pipe {
    fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
        if self.closing.try_recv() == Err(mpsc::TryRecvError::Disconnected) {
            return Err(io::ErrorKind::BrokenPipe.into());
        }
        self.partial.extend_from_slice(bytes);
        while let Some(end) = self.partial.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.partial.drain(..=end).collect();
            let _ = self.sender.send(String::from_utf8(line).expect("utf-8"));
        }
        Ok(bytes.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The read end of the pipe.
struct Lines {
    receiver: Receiver<String>,
    _closed: Sender<()>,
}

impl Lines {
    /// The next line within `wait`, or `None` when none comes in time.
    fn next_within(&self, wait: Duration) -> Option<String> {
        match self.receiver.recv_timeout(wait) {
            Ok(line) => Some(line),
            Err(RecvTimeoutError::Timeout) => None,
            Err(RecvTimeoutError::Disconnected) => None,
        }
    }

    /// The next line, which must come within `WAIT`.
    fn next(&self) -> String {
        self.next_within(WAIT).expect("a line within the wait")
    }
}

fn new(to: &str, title: &str) -> NewRequest {
    NewRequest {
        to: to.to_owned(),
        title: title.to_owned(),
        body: None,
        goal: None,
    }
}

fn space_of(repo: &Path) -> String {
    let text = fs::read_to_string(repo.join("nexus-flow.toml")).unwrap();
    let line = text.lines().find(|l| l.starts_with("repository")).unwrap();
    line.split('"').nth(1).unwrap().to_owned()
}

/// The golden file `name`, with what each run draws anew filled in.
fn golden(name: &str, fills: &[(&str, String)]) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    let mut text = fs::read_to_string(path).unwrap();
    for (placeholder, value) in fills {
        text = text.replace(placeholder, value);
    }
    text
}

#[test]
fn watch_prints_a_line_per_change_in_the_golden_format_until_stdout_closes() {
    let group = Group::new("request-watch-golden");
    let asked = json(&group.nxs(
        "app",
        &[
            "request",
            "create",
            "--to",
            "central-infra",
            "--title",
            "A webhook",
        ],
    ));
    let key = asked["key"].as_str().unwrap().to_owned();
    let mut second = group.synced("second");
    let other = block_on(second.repository()).unwrap();
    let ticket = block_on(second.ticket_create(NewTicket {
        kind: "feature".to_owned(),
        title: "Build the webhook".to_owned(),
        description: "For app".to_owned(),
        ..NewTicket::default()
    }))
    .unwrap();
    block_on(second.sync(Some(WAIT))).unwrap();
    drop(group.synced("data"));

    let (lines, running) = group.watch(&["request", "watch"]);
    let mut printed = vec![lines.next()];
    let mut remote = |write: &mut dyn FnMut(&Engine)| {
        write(&second);
        block_on(second.sync(Some(WAIT))).unwrap();
        printed.push(lines.next());
    };
    remote(&mut |e| {
        block_on(e.request_create(&other, new("app", "A client"))).unwrap();
    });
    remote(&mut |e| {
        block_on(e.request_transition(&other, &key, RequestTransition::Accept, None)).unwrap();
    });
    remote(&mut |e| {
        block_on(e.request_comment(&other, &key, "Which events?")).unwrap();
    });
    remote(&mut |e| {
        block_on(e.request_link(&other, &key, &ticket.id)).unwrap();
    });
    assert_eq!(lines.next_within(QUIET), None, "a line too many");
    drop(lines);
    block_on(second.request_comment(&other, &key, "After the pipe closed")).unwrap();
    block_on(second.sync(Some(WAIT))).unwrap();
    let out = running.join().unwrap();

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let first = group.synced("data");
    let own = block_on(first.repository()).unwrap();
    let shown = block_on(first.request(&own, &key)).unwrap();
    let client: Value = serde_json::from_str(&printed[1]).unwrap();
    let client = &client["request"];
    let text = |v: &Value| v.as_str().unwrap().to_owned();
    let fills = [
        ("<webhook-id>", shown.request.id.clone()),
        ("<webhook-key>", key.clone()),
        ("<webhook-at>", shown.request.opened_at.clone()),
        ("<accepted-at>", shown.request.status_at.clone()),
        ("<client-id>", text(&client["id"])),
        ("<client-key>", text(&client["key"])),
        ("<client-at>", text(&client["opened_at"])),
        ("<status-id>", shown.thread[0].id.clone()),
        ("<status-at>", shown.thread[0].at.clone()),
        ("<comment-id>", shown.thread[1].id.clone()),
        ("<comment-at>", shown.thread[1].at.clone()),
        ("<first>", shown.request.opened_by.clone()),
        ("<second>", shown.thread[0].author.clone()),
        ("<infra>", space_of(&group.repo("infra"))),
        ("<app>", space_of(&group.repo("app"))),
    ];
    assert_eq!(printed.concat(), golden("request-watch.jsonl", &fills));
}

#[test]
fn watch_once_ignores_local_changes_and_exits_after_the_first_remote_one() {
    let group = Group::new("request-watch-once");
    let second = group.synced("second");
    let other = block_on(second.repository()).unwrap();
    let away = block_on(second.request_create(&other, new("app", "While you were away")))
        .unwrap()
        .request;
    let mut second = second;
    block_on(second.sync(Some(WAIT))).unwrap();
    drop(group.synced("data"));

    let (lines, running) = group.watch(&["request", "watch", "--once"]);
    let snapshot: Value = serde_json::from_str(&lines.next()).unwrap();
    let local = group.nxs(
        "infra",
        &[
            "request",
            "create",
            "--to",
            "app",
            "--title",
            "Written here",
        ],
    );
    assert_eq!(local.code, 0, "{}", stdout(&local));
    let comment = group.nxs(
        "infra",
        &["request", "comment", &away.key, "--body", "Seen here"],
    );
    assert_eq!(comment.code, 0, "{}", stdout(&comment));
    let quiet = lines.next_within(QUIET);
    let still_running = !running.is_finished();
    block_on(second.request_comment(&other, &away.key, "From the other device")).unwrap();
    block_on(second.sync(Some(WAIT))).unwrap();
    let out = running.join().unwrap();

    assert_eq!(snapshot["change"], "snapshot");
    assert_eq!(snapshot["origin"], "local");
    assert_eq!(snapshot["request"]["id"], away.id.as_str());
    assert_eq!(snapshot["entry"], Value::Null);
    assert_eq!(quiet, None, "a line for a local change");
    assert!(still_running, "the watch exited on a local change");
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let remote: Value = serde_json::from_str(&lines.next()).unwrap();
    assert_eq!(remote["change"], "comment");
    assert_eq!(remote["origin"], "remote");
    assert_eq!(remote["request"]["id"], away.id.as_str());
    assert_eq!(remote["entry"]["body"], "From the other device");
    assert_eq!(
        lines.next_within(QUIET),
        None,
        "a line after the remote one"
    );
}

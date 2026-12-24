//! What the tests of `nxs session request-pairing` on manufakt.io's page share (RFC 0012, "A cloud
//! session starts a project"; NXS-606): the link's fragment, what the page signs for a session,
//! the run of the command on a thread while the test plays the page, and the device that follows
//! the account's pairing mailbox. The page is played by the test, which signs as RFC 0012 has it
//! ([`sign_session_account`]).

#![allow(dead_code)]

use std::collections::BTreeMap;
use std::io::{self, Write};
use std::path::Path;
use std::sync::mpsc::{self, Receiver, Sender};
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use nexus_flow_facade::{set_relay, AccountRequest, Engine};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::common::{self, block_on, options};
use crate::session_sign_in::{run_to, Setup};

/// How long the relay may take before a test fails.
pub const WAIT: Duration = Duration::from_secs(30);

/// The checkout's origin in these tests, a forge's.
pub const ORIGIN: &str = "https://github.com/example-org/example-repo.git";

/// The fragment of `url`'s link as its keys and values in order, percent-decoded.
pub fn fragment(url: &str) -> Vec<(String, String)> {
    let (_, fragment) = url.split_once('#').expect("a fragment");
    fragment
        .split('&')
        .map(|pair| {
            let (key, value) = pair.split_once('=').expect("key=value");
            (key.to_owned(), decode(value))
        })
        .collect()
}

/// `value`, percent-decoded.
pub fn decode(value: &str) -> String {
    let bytes = value.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            out.push(u8::from_str_radix(&value[i + 1..i + 3], 16).unwrap());
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8(out).unwrap()
}

/// What the page signs for a session (RFC 0012, "The account, signed for the session"): `sig`,
/// HMAC-SHA256 under the link's `key` over `nexus-flow-session-v1`, a line feed and
/// `identity=<identity>&member=<member>&code=<code>`, an absent code written empty; and `id`, the
/// first 16 bytes of HMAC-SHA256 under `key` over `nexus-flow-session-id-v1`. Both base64url
/// without padding.
pub struct SessionAccount {
    pub id: String,
    pub sig: String,
}

pub fn sign_session_account(
    key: &str,
    identity: &str,
    member: &str,
    code: Option<&str>,
) -> Option<SessionAccount> {
    let key = URL_SAFE_NO_PAD.decode(key).ok()?;
    let signed = format!(
        "nexus-flow-session-v1\nidentity={identity}&member={member}&code={}",
        code.unwrap_or_default()
    );
    Some(SessionAccount {
        id: URL_SAFE_NO_PAD.encode(&hmac(&key, b"nexus-flow-session-id-v1")[..16]),
        sig: URL_SAFE_NO_PAD.encode(hmac(&key, signed.as_bytes())),
    })
}

/// HMAC-SHA256 (RFC 2104) of `message` under a `key` of at most 64 bytes.
pub fn hmac(key: &[u8], message: &[u8]) -> [u8; 32] {
    let mut block = [0u8; 64];
    block[..key.len()].copy_from_slice(key);
    let pad = |byte: u8| block.map(|b| b ^ byte);
    let inner = Sha256::new()
        .chain_update(pad(0x36))
        .chain_update(message)
        .finalize();
    Sha256::new()
        .chain_update(pad(0x5c))
        .chain_update(inner)
        .finalize()
        .into()
}

/// Hands each line `nxs` writes to the test as it comes.
pub struct Lines(pub Sender<Value>, pub Vec<u8>);

impl Write for Lines {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.1.extend_from_slice(buf);
        while let Some(end) = self.1.iter().position(|b| *b == b'\n') {
            let line: Vec<u8> = self.1.drain(..=end).collect();
            let _ = self
                .0
                .send(serde_json::from_slice(&line).expect("a JSON line"));
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        Ok(())
    }
}

/// The device of the setup's account, opened in its project at `dir`.
pub fn device_in(s: &Setup, dir: &Path) -> Engine {
    let setup = options(&s.base.join("data"));
    set_relay(&setup, &s.relay().url().parse().unwrap()).unwrap();
    block_on(Engine::open_with(dir, setup)).unwrap()
}

/// Runs `nxs session request-pairing <args>` as pm's session on a thread, while `page` acts with
/// the first line it wrote; gives the outcome and every line it wrote.
pub fn request_pairing(
    s: &Setup,
    args: &[&str],
    page: impl FnOnce(&Value, &Receiver<Value>),
) -> (nxs::Outcome, Vec<Value>) {
    let (sender, lines) = mpsc::channel();
    let mut argv = vec!["session", "request-pairing"];
    argv.extend_from_slice(args);
    thread::scope(|scope| {
        let running = scope.spawn(|| {
            let mut out = Lines(sender, Vec::new());
            run_to(&s.host, &s.base, &s.repo, Some(&s.session), &argv, &mut out)
        });
        let Ok(first) = lines.recv_timeout(WAIT) else {
            let outcome = running.join().unwrap();
            panic!("no first line: {}", common::stdout(&outcome));
        };
        let paged = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            page(&first, &lines);
        }));
        let outcome = running.join().unwrap();
        if let Err(panic) = paged {
            let why = panic
                .downcast_ref::<String>()
                .cloned()
                .or_else(|| panic.downcast_ref::<&str>().map(|s| (*s).to_owned()))
                .unwrap_or_default();
            panic!(
                "the page failed: {why}\nnxs exited {} with: {}",
                outcome.code,
                common::stdout(&outcome)
            );
        }
        let mut written = vec![first];
        written.extend(lines.try_iter());
        (outcome, written)
    })
}

/// What the page signs for the session of `open`'s link: the account `identity`, under the link's
/// key, kept by the fake backend under its `id` as `{identity, sig}`.
pub fn sign_on_the_page(s: &Setup, open: &Value, identity: &str) -> String {
    let link: BTreeMap<String, String> = fragment(open["pair_url"].as_str().unwrap())
        .into_iter()
        .collect();
    let signed = sign_session_account(
        &link["key"],
        identity,
        &link["member"],
        link.get("code").map(String::as_str),
    )
    .unwrap();
    s.fake.state.lock().unwrap().session_accounts.insert(
        signed.id.clone(),
        json!({"identity": identity, "sig": signed.sig}),
    );
    signed.id
}

/// Follows the account's pairing mailbox from `device`, and waits until its sync has caught up,
/// so the relay holds the mailbox before the session posts to it, as
/// [`Engine::pairing_requests`] waits.
pub fn following(device: &mut Engine) -> impl Sized {
    let following = block_on(device.follow_account_requests()).unwrap();
    block_on(device.all_caught_up(Some(WAIT))).unwrap();
    following
}

/// The open requests of the account's mailbox, as the page lists them, once there are `count`.
pub fn listed_once(device: &Engine, count: usize) -> Vec<AccountRequest> {
    let until = Instant::now() + WAIT;
    loop {
        let open = device.account_requests().unwrap();
        if open.len() == count || Instant::now() >= until {
            return open;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

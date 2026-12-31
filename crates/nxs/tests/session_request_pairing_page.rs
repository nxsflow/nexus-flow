//! `nxs session request-pairing` on manufakt.io's page (RFC 0012, "A cloud session starts a
//! project", "The session's link", "The account, signed for the session"; RFC 0011's lines "On
//! manufakt.io's page"; NXS-606): pm's session, signed in to manufakt.io, in a checkout whose
//! `nexus-flow.toml` names no account, prints first the link the person opens, with the
//! checkout's origin, the space `nexus-flow.toml` names, the role `pm`, the session's name, its
//! member id and a key it keeps in memory only. It then asks manufakt.io's backend for the account
//! the page signed for it under that key (`sessionAccountApi.take`), takes only an answer whose
//! `sig` holds, posts its request to that account's mailbox, prints the two words a device of the
//! account challenged it for, and `paired` once that device accepted. A checkout without an
//! origin on a forge is `validation` before any link, and no signed identity before the wait ends
//! is `timeout`, with nothing posted.
//!
//! The page is played by the test, which signs as RFC 0012 has it ([`sign_session_account`]), the
//! device by the account's device database; the
//! broker, the backend and the relay's gate are fakes (`common/manufaktio.rs`), in front of
//! NoCentralDB's test relay. Every test of this file holds [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/page.rs"]
mod page;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};

use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use base64::Engine as _;
use common::block_on;
use nexus_flow_facade::{Engine, PairingKind, PairingRequest, PairingRequests, SpaceId};
use page::{
    device_in, following, fragment, listed_once, request_pairing, sign_on_the_page,
    sign_session_account, ORIGIN, WAIT,
};
use serde_json::{json, Value};
use session_sign_in::{env, error, ok, Setup};

/// Gives the setup's checkout the git remote `origin` at `url`.
fn set_origin(repo: &Path, url: &str) {
    let git = |args: &[&str]| {
        let out = Command::new("git")
            .arg("-C")
            .arg(repo)
            .args(args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    };
    if !repo.join(".git").exists() {
        git(&["init", "-q"]);
    }
    git(&["remote", "add", "origin", url]);
}

/// The identity of the setup's device's account.
fn device_identity(s: &Setup) -> String {
    ok(&s.device(&["account", "identity"]))["account_identity"]
        .as_str()
        .unwrap()
        .to_owned()
}

/// A setup whose device holds the account its backend knows, whose `nexus-flow.toml` names no
/// account, whose checkout has the origin `origin`, and whose pm session is signed in to the
/// staging stage.
fn on_the_page(test: &str, origin: Option<&str>) -> Setup {
    let s = Setup::with_account(test);
    if let Some(origin) = origin {
        set_origin(&s.repo, origin);
    }
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));
    s
}

/// The space `nexus-flow.toml` names.
fn named_space(s: &Setup) -> String {
    let text = std::fs::read_to_string(s.repo.join("nexus-flow.toml")).unwrap();
    let value: toml::Value = text.parse().unwrap();
    value["space"]["repository"].as_str().unwrap().to_owned()
}

/// The device of the setup's account, following its pairing mailbox on the relay behind the gate.
fn device(s: &Setup) -> Engine {
    device_in(s, &s.repo)
}

/// The open requests once there are `count` of them.
fn open_once(requests: &PairingRequests<'_>, count: usize) -> Vec<PairingRequest> {
    let until = Instant::now() + WAIT;
    loop {
        let open = requests.open();
        if open.len() == count || Instant::now() >= until {
            return open;
        }
        thread::sleep(Duration::from_millis(50));
    }
}

#[test]
fn the_first_line_is_the_link_with_the_origin_the_space_the_role_and_a_key_of_its_own() {
    let _env = env();
    let s = on_the_page("session-page-link", Some(ORIGIN));
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "30"], |_, _| {});

    assert_eq!(error(&outcome)["kind"], "timeout", "nothing was signed");
    let open = &lines[0];
    let mut keys: Vec<&str> = open
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["pair_url", "session", "state", "until"],
        "a signed-in session asks for no code: {open}"
    );
    assert_eq!(open["session"], s.session.as_str());
    assert_eq!(open["state"], "open");
    assert!(open["until"].as_str().unwrap().ends_with('Z'), "{open}");
    let url = open["pair_url"].as_str().unwrap();
    let connect = s.fake.stage("staging").connect;
    assert!(url.starts_with(&format!("{connect}/session#v=1&")), "{url}");
    let link = fragment(url);
    let names: Vec<&str> = link.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        names,
        ["v", "member", "host", "org", "repo", "space", "role", "session", "key"],
        "the keys in the RFC's order, without a code: {url}"
    );
    let link: BTreeMap<String, String> = link.into_iter().collect();
    assert_eq!(link["v"], "1");
    assert_eq!(link["host"], "github.com");
    assert_eq!(link["org"], "example-org");
    assert_eq!(link["repo"], "example-repo");
    assert_eq!(link["space"], named_space(&s));
    assert_eq!(link["role"], "pm");
    assert_eq!(link["session"], "nxs session pm on runner-7f3a");
    let key = URL_SAFE_NO_PAD.decode(&link["key"]).unwrap();
    assert_eq!(key.len(), 32, "32 random bytes in base64url");
    assert!(
        url.contains("&session=nxs%20session%20pm%20on%20runner-7f3a&"),
        "each value percent-encoded: {url}"
    );
    thread::sleep(Duration::from_secs(1));
    assert!(requests.open().is_empty(), "nothing was posted");
}

#[test]
fn each_run_draws_a_new_key() {
    let _env = env();
    let s = on_the_page("session-page-new-key", Some(ORIGIN));

    let (_, first) = request_pairing(&s, &["--timeout", "5"], |_, _| {});
    let (_, second) = request_pairing(&s, &["--timeout", "5"], |_, _| {});

    let key = |lines: &[Value]| {
        fragment(lines[0]["pair_url"].as_str().unwrap())
            .into_iter()
            .find(|(k, _)| k == "key")
            .unwrap()
            .1
    };
    assert_ne!(key(&first), key(&second));
}

#[test]
fn it_asks_the_backend_for_the_signed_account_under_the_id_of_its_key() {
    let _env = env();
    let s = on_the_page("session-page-take", Some(ORIGIN));

    let (outcome, lines) = request_pairing(&s, &["--timeout", "10"], |_, _| {});

    assert_eq!(error(&outcome)["kind"], "timeout");
    let link: BTreeMap<String, String> = fragment(lines[0]["pair_url"].as_str().unwrap())
        .into_iter()
        .collect();
    let id = sign_session_account(&link["key"], "", "", None).unwrap().id;
    let state = s.fake.state.lock().unwrap();
    let takes: Vec<&Value> = state
        .requests
        .iter()
        .filter(|r| r["method"] == "sessionAccountApi.take")
        .collect();
    assert!(!takes.is_empty(), "it polled");
    for take in takes {
        assert_eq!(take["params"], json!([{"id": id}]), "{take}");
    }
}

#[test]
fn a_signed_account_whose_sig_does_not_hold_is_ignored_and_nothing_is_posted() {
    let _env = env();
    let s = on_the_page("session-page-forged", Some(ORIGIN));
    s.fake.state.lock().unwrap().hold_take = true;
    let identity = device_identity(&s);
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, _) = request_pairing(&s, &["--timeout", "20"], |open, _| {
        let id = sign_on_the_page(&s, open, &identity);
        // The backend hands over another sig than the page's, as one that wrote it itself would.
        let forged = URL_SAFE_NO_PAD.encode([7u8; 32]);
        s.fake
            .state
            .lock()
            .unwrap()
            .session_accounts
            .insert(id, json!({"identity": identity, "sig": forged}));
    });

    assert_eq!(error(&outcome)["kind"], "timeout");
    thread::sleep(Duration::from_secs(1));
    assert!(requests.open().is_empty(), "nothing was posted");
}

#[test]
fn the_page_signs_the_account_and_the_session_posts_to_it_shows_the_words_and_is_paired() {
    let _env = env();
    let s = on_the_page("session-page-paired", Some(ORIGIN));
    s.fake.state.lock().unwrap().hold_take = true;
    let identity = device_identity(&s);
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();
    let before = s.fake.methods().len();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, lines| {
        sign_on_the_page(&s, open, &identity);
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");
        let pending = open_once(&requests, 1);
        assert_eq!(pending.len(), 1, "{pending:?}");
        assert_eq!(pending[0].kind(), PairingKind::Agent);
        let link: BTreeMap<String, String> = fragment(open["pair_url"].as_str().unwrap())
            .into_iter()
            .collect();
        assert_eq!(
            pending[0].member(),
            link["member"],
            "the page picks the request by the link's member id"
        );
        let positions = block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        assert_eq!(challenged["state"], "challenged", "{challenged}");
        assert_eq!(challenged["positions"], json!(positions));
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        let shown = format!(
            "Show the person these two words now: word {} is \"{}\", word {} is \"{}\".",
            positions[0], typed[0], positions[1], typed[1]
        );
        let next = challenged["next"].as_str().unwrap_or_default();
        assert!(
            next.starts_with(&shown) && next.contains("without waiting to be asked"),
            "the line tells the agent to show the words the page drew at once: {challenged}"
        );
        block_on(requests.accept(&pending[0], typed)).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    let states: Vec<&str> = lines.iter().map(|l| l["state"].as_str().unwrap()).collect();
    assert_eq!(
        states,
        ["open", "paired"],
        "waiting and challenged were read above, and no confirm line follows: {lines:?}"
    );
    let paired = &lines[1];
    assert_eq!(paired["session"], s.session.as_str());
    let mut keys: Vec<&str> = paired
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(keys, ["member", "session", "spaces", "state"], "{paired}");
    assert!(paired["spaces"].is_array(), "{paired}");
    let methods = s.fake.methods().split_off(before);
    assert!(
        !methods.iter().any(|m| m == "relayApi.accountIdentity"),
        "the backend's own account chooses nothing: {methods:?}"
    );

    // NXS-695: once paired, the session holds an account, so an error that finds no space keeps
    // its text and never sends it to pair again.
    let elsewhere = s.base.join("elsewhere");
    std::fs::create_dir_all(&elsewhere).unwrap();
    let prime = session_sign_in::run_to(
        &s.host,
        &s.base,
        &elsewhere,
        Some(&s.session),
        &["prime", "--json"],
        &mut std::io::sink(),
    );
    let no_space = error(&prime);
    assert_eq!(no_space["kind"], "no_workspace", "{no_space}");
    assert_eq!(
        no_space["msg"],
        format!(
            "no nexus-flow.toml in {} or any folder above it; run nxs sync at the repository's root to find or create its space, or nxs init to work without a relay",
            elsewhere.display()
        ),
        "a paired session keeps the text"
    );
}

#[test]
fn the_waiting_line_names_the_account_the_page_signed() {
    let _env = env();
    let s = on_the_page("session-page-waiting", Some(ORIGIN));
    s.fake.state.lock().unwrap().hold_take = true;
    let identity = device_identity(&s);
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, _| {
        sign_on_the_page(&s, open, &identity);
        let pending = open_once(&requests, 1);
        block_on(requests.decline(&pending[0])).unwrap();
    });

    assert_eq!(error(&outcome)["kind"], "pairing_declined");
    let waiting = &lines[1];
    let mut keys: Vec<&str> = waiting
        .as_object()
        .unwrap()
        .keys()
        .map(String::as_str)
        .collect();
    keys.sort_unstable();
    assert_eq!(
        keys,
        ["account_identity", "session", "state", "until"],
        "{waiting}"
    );
    assert_eq!(waiting["state"], "waiting");
    assert_eq!(waiting["account_identity"], identity.as_str());
}

#[test]
fn a_checkout_without_an_origin_is_refused_with_validation_before_any_link() {
    let _env = env();
    let s = on_the_page("session-page-no-origin", None);

    let out = s.session(&["session", "request-pairing", "--timeout", "5"]);

    let err = error(&out);
    assert_eq!(err["kind"], "validation", "{err}");
    let msg = err["msg"].as_str().unwrap();
    assert!(msg.contains("origin"), "{err}");
    assert!(!common::stdout(&out).contains("pair_url"), "no link");
    let methods = s.fake.methods();
    assert!(
        !methods.iter().any(|m| m == "sessionAccountApi.take"),
        "{methods:?}"
    );
}

#[test]
fn a_checkout_whose_origin_is_a_loopback_proxy_is_refused_with_validation() {
    let _env = env();
    let s = on_the_page(
        "session-page-loopback-origin",
        Some("http://proxy@127.0.0.1:41000/git/example-org/example-repo"),
    );

    let out = s.session(&["session", "request-pairing", "--timeout", "5"]);

    let err = error(&out);
    assert_eq!(err["kind"], "validation", "{err}");
    assert!(err["msg"].as_str().unwrap().contains("forge"), "{err}");
    assert!(!common::stdout(&out).contains("pair_url"), "no link");
}

#[test]
fn a_session_not_signed_in_asks_for_a_device_code_which_the_link_carries_and_the_page_signs() {
    let _env = env();
    let s = Setup::with_account("session-page-device-code");
    set_origin(&s.repo, ORIGIN);
    s.fake.state.lock().unwrap().hold_take = true;
    let identity = device_identity(&s);
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, lines| {
        sign_on_the_page(&s, open, &identity);
        let signed_in = lines.recv_timeout(WAIT).expect("the signed_in line");
        assert_eq!(signed_in["state"], "signed_in", "{signed_in}");
        assert_eq!(signed_in["session"], s.session.as_str());
        assert!(
            signed_in["signed_in_until"]
                .as_str()
                .unwrap()
                .ends_with('Z'),
            "{signed_in}"
        );
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["account_identity"], identity.as_str(), "{waiting}");
        let pending = open_once(&requests, 1);
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        block_on(requests.accept(&pending[0], typed)).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    let open = &lines[0];
    assert_eq!(open["state"], "open", "{open}");
    let user_code = open["user_code"]
        .as_str()
        .expect("the device code's user code");
    let link = fragment(open["pair_url"].as_str().unwrap());
    let names: Vec<&str> = link.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        names,
        ["v", "code", "member", "host", "org", "repo", "space", "role", "session", "key"],
        "{open}"
    );
    let link: BTreeMap<String, String> = link.into_iter().collect();
    assert_eq!(link["code"], user_code);
    let state = s.fake.state.lock().unwrap();
    let asked = state
        .device_requests
        .last()
        .expect("a device code was asked for");
    assert_eq!(
        asked["session_name"], link["session"],
        "the page shows the name the device code request sent"
    );
    drop(state);
    assert_eq!(lines.last().unwrap()["state"], "paired", "{lines:?}");
}

/// Writes `identity` as `[sync] account` into the repository's `nexus-flow.toml`, as the owner
/// commits it.
fn commit_account(repo: &Path, identity: &str) {
    let file = repo.join("nexus-flow.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let line = format!("account = \"{identity}\"\n");
    let edited = match text.find("[sync]\n") {
        Some(at) => {
            let end = at + "[sync]\n".len();
            format!("{}{line}{}", &text[..end], &text[end..])
        }
        None => format!("{text}\n[sync]\n{line}"),
    };
    std::fs::write(&file, edited).unwrap();
}

/// A generated account identity, 64 lowercase hex digits, of no account the test relay holds.
fn generated_identity() -> String {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).unwrap();
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

/// [`on_the_page`] with the device's account committed in `nexus-flow.toml`.
fn committed(test: &str) -> Setup {
    let s = on_the_page(test, Some(ORIGIN));
    commit_account(&s.repo, &device_identity(&s));
    s
}

#[test]
fn with_a_committed_account_it_prints_the_link_and_posts_at_once_for_a_terminal_to_accept() {
    let _env = env();
    let s = committed("session-page-committed-terminal");
    let identity = device_identity(&s);
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, lines| {
        assert_eq!(open["state"], "open", "{open}");
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");
        assert_eq!(waiting["account_identity"], identity.as_str(), "{waiting}");
        // Nothing was signed on the page: the person accepts in a terminal.
        let pending = open_once(&requests, 1);
        assert_eq!(pending.len(), 1, "posted without waiting for the page");
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        block_on(requests.accept(&pending[0], typed)).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    let states: Vec<&str> = lines.iter().map(|l| l["state"].as_str().unwrap()).collect();
    assert_eq!(
        states,
        ["open", "paired", "confirm"],
        "RFC 0011's lines follow when the page signed nothing: {lines:?}"
    );
    assert!(
        lines[1]["invitation"]
            .as_str()
            .unwrap()
            .starts_with("ncdb-invite-"),
        "{lines:?}"
    );
}

#[test]
fn with_a_committed_account_a_page_that_signs_another_account_is_forbidden_and_withdraws() {
    let _env = env();
    let s = committed("session-page-committed-other");
    s.fake.state.lock().unwrap().hold_take = true;
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, _) = request_pairing(&s, &["--timeout", "60"], |open, _| {
        assert_eq!(open_once(&requests, 1).len(), 1, "posted at once");
        sign_on_the_page(&s, open, &generated_identity());
    });

    let err = error(&outcome);
    assert_eq!(err["kind"], "forbidden", "{err}");
    assert!(
        err["msg"].as_str().unwrap().contains("nexus-flow.toml"),
        "{err}"
    );
    assert!(
        open_once(&requests, 0).is_empty(),
        "the request was withdrawn"
    );
}

#[test]
fn with_a_committed_account_a_page_that_signs_the_same_account_pairs_without_a_confirm_line() {
    let _env = env();
    let s = committed("session-page-committed-same");
    s.fake.state.lock().unwrap().hold_take = true;
    let identity = device_identity(&s);
    let mut device = device(&s);
    let requests = block_on(device.pairing_requests(Some(WAIT))).unwrap();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, lines| {
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");
        sign_on_the_page(&s, open, &identity);
        let pending = open_once(&requests, 1);
        // The session took the page's identity before the page challenges.
        thread::sleep(Duration::from_secs(1));
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        block_on(requests.accept(&pending[0], typed)).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    let states: Vec<&str> = lines.iter().map(|l| l["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["open", "paired"], "{lines:?}");
    assert!(lines[1]["spaces"].is_array(), "{lines:?}");
}

#[test]
fn a_checkout_without_nexus_flow_toml_starts_pm_and_prints_the_link_without_a_space() {
    let _env = env();
    let s = Setup::bare("session-page-bare", ORIGIN);
    assert!(!s.repo.join("nexus-flow.toml").exists());

    let (outcome, lines) = request_pairing(&s, &["--timeout", "10"], |_, _| {});

    assert_eq!(error(&outcome)["kind"], "timeout", "nothing was signed");
    let open = &lines[0];
    assert_eq!(open["state"], "open", "{open}");
    assert!(
        open["user_code"].is_string(),
        "it asked for a device code: {open}"
    );
    let link = fragment(open["pair_url"].as_str().unwrap());
    let names: Vec<&str> = link.iter().map(|(k, _)| k.as_str()).collect();
    assert_eq!(
        names,
        ["v", "code", "member", "host", "org", "repo", "role", "session", "key"],
        "no space before the page creates or picks one: {open}"
    );
    let link: BTreeMap<String, String> = link.into_iter().collect();
    assert_eq!(link["repo"], "example-repo");
    assert_eq!(lines[1]["state"], "signed_in", "{lines:?}");
    assert!(
        !s.repo.join("nexus-flow.toml").exists(),
        "the session writes no nexus-flow.toml before it holds a space"
    );
}

#[test]
fn a_checkout_without_nexus_flow_toml_is_paired_into_the_spaces_add_session_adds_it_to() {
    let _env = env();
    let s = Setup::bare_with_account("session-page-bare-paired", ORIGIN);
    assert!(!s.repo.join("nexus-flow.toml").exists());
    s.fake.state.lock().unwrap().hold_take = true;
    let account = s.base.join("account");
    let identity = ok(&common::nxs(&s.base, &account, &["account", "identity"]))
        ["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();
    let text = std::fs::read_to_string(account.join("nexus-flow.toml")).unwrap();
    let value: toml::Value = text.parse().unwrap();
    let space: SpaceId = value["space"]["repository"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    let mut device = device_in(&s, &account);
    let _following = following(&mut device);

    let page_added = std::sync::Mutex::new(Vec::new());
    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, lines| {
        sign_on_the_page(&s, open, &identity);
        let signed_in = lines.recv_timeout(WAIT).expect("the signed_in line");
        assert_eq!(signed_in["state"], "signed_in", "{signed_in}");
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["account_identity"], identity.as_str(), "{waiting}");
        let pending = listed_once(&device, 1);
        assert_eq!(pending.len(), 1, "{pending:?}");
        assert_eq!(pending[0].kind(), "agent");
        let link: BTreeMap<String, String> = fragment(open["pair_url"].as_str().unwrap())
            .into_iter()
            .collect();
        assert_eq!(pending[0].member(), link["member"]);
        let positions = block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        assert_eq!(challenged["positions"], json!(positions), "{challenged}");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        let added =
            block_on(device.add_session(&pending[0], typed, space, &link["session"])).unwrap();
        assert_eq!(added.member, link["member"]);
        assert!(added.spaces.contains(&space), "{:?}", added.spaces);
        *page_added.lock().unwrap() = added.spaces;
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    let states: Vec<&str> = lines.iter().map(|l| l["state"].as_str().unwrap()).collect();
    assert_eq!(states, ["open", "paired"], "{lines:?}");
    let link: BTreeMap<String, String> = fragment(lines[0]["pair_url"].as_str().unwrap())
        .into_iter()
        .collect();
    assert!(!link.contains_key("space"), "{link:?}");
    let paired = &lines[1];
    assert_eq!(paired["session"], s.session.as_str());
    assert_eq!(paired["member"], link["member"].as_str(), "{paired}");
    let mut reached: Vec<String> = paired["spaces"]
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_owned())
        .collect();
    reached.sort();
    let mut added: Vec<String> = page_added
        .into_inner()
        .unwrap()
        .iter()
        .map(ToString::to_string)
        .collect();
    added.sort();
    assert_eq!(
        reached, added,
        "every space addSession added the session to reached it, the repository space among them: {paired}"
    );
    assert!(paired.get("next").is_none(), "{paired}");
}

#[test]
fn a_session_the_page_accepts_into_no_space_is_paired_with_no_spaces_and_says_sync_brings_them() {
    let _env = env();
    let s = Setup::bare_with_account("session-page-bare-no-space", ORIGIN);
    s.fake.state.lock().unwrap().hold_take = true;
    let account = s.base.join("account");
    let identity = ok(&common::nxs(&s.base, &account, &["account", "identity"]))
        ["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut device = device_in(&s, &account);
    let _following = following(&mut device);

    let (outcome, lines) = request_pairing(&s, &["--timeout", "20"], |open, lines| {
        sign_on_the_page(&s, open, &identity);
        lines.recv_timeout(WAIT).expect("the signed_in line");
        lines.recv_timeout(WAIT).expect("the waiting line");
        let pending = listed_once(&device, 1);
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        let added = block_on(pending[0].accept_into(typed, &[])).unwrap();
        assert!(added.is_empty(), "{added:?}");
    });

    assert_eq!(
        outcome.code,
        0,
        "the pairing holds, so pm does not retry it: {}",
        common::stdout(&outcome)
    );
    let paired = lines.last().unwrap();
    assert_eq!(paired["state"], "paired", "{lines:?}");
    assert_eq!(paired["spaces"], json!([]), "{paired}");
    let next = paired["next"].as_str().expect("a next");
    assert!(next.contains("nxs sync"), "{next}");
}

#[test]
fn a_mailbox_that_reaches_the_relay_after_the_session_posted_is_waited_for_until_the_run_ends() {
    let _env = env();
    let s = Setup::bare_with_account("session-page-late-mailbox", ORIGIN);
    s.fake.state.lock().unwrap().hold_take = true;
    let account = s.base.join("account");
    let identity = ok(&common::nxs(&s.base, &account, &["account", "identity"]))
        ["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut device = device_in(&s, &account);

    let (outcome, lines) = request_pairing(&s, &["--timeout", "15"], |open, lines| {
        sign_on_the_page(&s, open, &identity);
        lines.recv_timeout(WAIT).expect("the signed_in line");
        // The relay holds no mailbox for the account yet: the browser's device has not reached it.
        let awaited = lines.recv_timeout(WAIT).expect("the mailbox line");
        assert_eq!(awaited["state"], "mailbox_awaited", "{awaited}");
        assert_eq!(awaited["account_identity"], identity.as_str(), "{awaited}");
        assert!(awaited["until"].is_string(), "{awaited}");
        let _following = following(&mut device);
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");
        let pending = listed_once(&device, 1);
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        block_on(pending[0].accept_into(typed, &[])).unwrap();
    });

    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    assert_eq!(lines.last().unwrap()["state"], "paired", "{lines:?}");
}

#[test]
fn a_mailbox_that_never_reaches_the_relay_is_not_found_once_the_run_ends() {
    let _env = env();
    let s = Setup::bare_with_account("session-page-no-mailbox", ORIGIN);
    s.fake.state.lock().unwrap().hold_take = true;
    let account = s.base.join("account");
    let identity = ok(&common::nxs(&s.base, &account, &["account", "identity"]))
        ["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();

    let (outcome, lines) = request_pairing(&s, &["--timeout", "6"], |open, lines| {
        sign_on_the_page(&s, open, &identity);
        lines.recv_timeout(WAIT).expect("the signed_in line");
        let awaited = lines.recv_timeout(WAIT).expect("the mailbox line");
        assert_eq!(awaited["state"], "mailbox_awaited", "{awaited}");
    });

    assert_eq!(outcome.code, 1, "{}", common::stdout(&outcome));
    let error = common::stdout(&outcome);
    assert!(error.contains("\"not_found\""), "{error}");
    assert!(error.contains("open the requests once"), "{error}");
    assert!(lines.iter().all(|l| l["state"] != "waiting"), "{lines:?}");
}

/// The space `nexus-flow.toml` names as the coordination space.
fn named_coordination(s: &Setup) -> SpaceId {
    let text = std::fs::read_to_string(s.repo.join("nexus-flow.toml")).unwrap();
    let value: toml::Value = text.parse().unwrap();
    value["space"]["coordination"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap()
}

/// NXS-659: the page adds pm with `coordination`, the repository's coordination space, in the
/// same accept as the repository space, with the role record and the same tag there, so pm posts
/// to the owner's board with no step in a terminal of the person's device: no `nxs member add`.
#[test]
fn add_session_with_the_coordination_lets_pm_post_to_the_board_with_no_terminal_step() {
    let _env = env();
    let s = paired_with_the_coordination("session-page-add-session-coordination");

    ok(&s.session(&["sync", "--timeout", "30"]));
    let entry = ok(&post(&s));
    assert_eq!(entry["summary"], "May pm ship it?", "{entry}");
}

/// NXS-643: pm's session, paired with the coordination, in a checkout whose `nexus-flow.toml` has
/// no `[space] coordination` line, such as one committed before the coordination existed, uses the
/// one coordination its database holds and posts to the owner's board (RFC 0013, "The coordination
/// join lives in the spaces").
#[test]
fn a_session_without_the_coordination_line_uses_the_one_coordination_it_holds() {
    let _env = env();
    let s = paired_with_the_coordination("session-page-coordination-no-line");
    ok(&s.session(&["sync", "--timeout", "30"]));
    without_the_coordination_line(&s);

    let entry = ok(&post(&s));
    assert_eq!(entry["summary"], "May pm ship it?", "{entry}");
}

/// NXS-643: a session that holds two coordinations, and a checkout without the line, is refused
/// with both, and told to name one in `nexus-flow.toml`.
#[test]
fn a_session_holding_two_coordinations_without_the_line_is_refused_with_both() {
    let _env = env();
    let s = paired_with_the_coordination("session-page-coordination-two");
    let first = named_coordination(&s);
    let second = other_coordination(&s, true);
    ok(&s.session(&["sync", "--timeout", "30"]));
    without_the_coordination_line(&s);

    let refused = error(&post(&s));

    let msg = refused["msg"].as_str().unwrap();
    assert!(
        msg.contains(&first.to_string()) && msg.contains(&second.to_string()),
        "{refused}"
    );
    assert!(msg.contains("[space]"), "{refused}");
}

/// NXS-643: a session that holds no coordination, in a checkout without the line, is refused as
/// before: the file names none.
#[test]
fn a_session_holding_no_coordination_without_the_line_is_refused_as_before() {
    let _env = env();
    let s = paired_with("session-page-coordination-none", false);
    ok(&s.session(&["sync", "--timeout", "30"]));
    without_the_coordination_line(&s);

    let refused = error(&post(&s));

    assert!(
        refused["msg"]
            .as_str()
            .unwrap()
            .contains("names no coordination space"),
        "{refused}"
    );
}

/// NXS-643: a file that names a coordination holds, even where the session holds another one: the
/// session is refused as not holding the named one.
#[test]
fn a_file_that_names_a_coordination_wins_over_the_one_the_session_holds() {
    let _env = env();
    let s = paired_with_the_coordination("session-page-coordination-file-wins");
    let named = other_coordination(&s, false);
    ok(&s.session(&["sync", "--timeout", "30"]));
    let file = s.repo.join("nexus-flow.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let held = named_coordination(&s).to_string();
    std::fs::write(&file, text.replace(&held, &named.to_string())).unwrap();

    let refused = error(&post(&s));

    assert!(
        refused["msg"]
            .as_str()
            .unwrap()
            .contains(&format!("holds none of the coordination space {named}")),
        "{refused}"
    );
}

/// Takes the `[space] coordination` line out of the checkout's `nexus-flow.toml`.
fn without_the_coordination_line(s: &Setup) {
    let file = s.repo.join("nexus-flow.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    let without: String = text
        .lines()
        .filter(|line| !line.trim_start().starts_with("coordination"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_ne!(text, without, "the file named the coordination: {text}");
    std::fs::write(&file, without).unwrap();
}

/// A second repository of the device, `other`, with a coordination of its own, which the device
/// adds pm's session to as pm when `add` is set; returns that coordination.
fn other_coordination(s: &Setup, add: bool) -> SpaceId {
    let other = s.base.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let in_other = |args: &[&str]| ok(&session_sign_in::run(&s.host, &s.base, &other, None, args));
    in_other(&["init"]);
    let created = in_other(&["space", "create-coordination", "--name", "infra"]);
    if add {
        let invitation = ok(&s.session(&["session", "invitation"]));
        let invitation = invitation["invitation"].as_str().unwrap();
        in_other(&["member", "add", invitation, "--role", "pm"]);
        in_other(&["sync", "--timeout", "30"]);
    }
    created["coordination"].as_str().unwrap().parse().unwrap()
}

/// pm's session posts an entry to the owner's board.
fn post(s: &Setup) -> nxs::Outcome {
    s.session(&[
        "needs-owner",
        "post",
        "--url",
        "https://example.com/question",
        "--summary",
        "May pm ship it?",
        "--priority",
        "P2",
        "--no-goal",
    ])
}

/// A committed setup whose device created the coordination `app`, and pm's session paired on the
/// page and added there with `addSession`'s `coordination` (NXS-659).
fn paired_with_the_coordination(name: &str) -> Setup {
    paired_with(name, true)
}

/// A committed setup whose device created the coordination `app`, and pm's session paired on the
/// page, added to the coordination too with `addSession`'s `coordination` when `coordination` is
/// set.
fn paired_with(name: &str, with_coordination: bool) -> Setup {
    let s = committed(name);
    s.fake.state.lock().unwrap().hold_take = true;
    ok(&s.device(&["space", "create-coordination", "--name", "app"]));
    let identity = device_identity(&s);
    let space: SpaceId = named_space(&s).parse().unwrap();
    let coordination = named_coordination(&s);
    let mut device = device(&s);
    let _following = following(&mut device);

    let (outcome, lines) = request_pairing(&s, &["--timeout", "60"], |open, lines| {
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");
        sign_on_the_page(&s, open, &identity);
        let pending = listed_once(&device, 1);
        assert_eq!(pending.len(), 1, "{pending:?}");
        thread::sleep(Duration::from_secs(1));
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        let added = block_on(device.add_session_with(
            &pending[0],
            typed,
            space,
            with_coordination.then_some(coordination),
            "nxs session pm",
        ))
        .unwrap();
        assert_eq!(
            added.spaces.contains(&coordination),
            with_coordination,
            "the coordination is among the spaces when it was named: {:?}",
            added.spaces
        );
    });
    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    assert_eq!(lines.last().unwrap()["state"], "paired", "{lines:?}");
    drop(device);
    s
}

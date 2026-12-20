//! Leg 2 of the sync setup when `nxs` holds the person's account and the browser joins (RFC 0012,
//! "Leg 2: the pairing", `join=browser`; NXS-536): the loopback answers the broker's callback with
//! a 303 back to the connect page, whose fragment carries the account's identity and `join` under
//! an HMAC of the run's `mac`. The page opens a pairing database, waits for an answer from the
//! account through the relay, and hands its invitation to the loopback's `/pair` in a new tab;
//! `nxs` takes it only with the run's state and an HMAC that holds, pairs it through the relay, and
//! writes its records. No invitation reaches the backend or the broker.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::io::Write;
use std::net::TcpStream;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use common::{block_on, json, options, stdout};
use manufaktio::still_open;
use nexus_flow_facade::Engine;
use setup::{enter, Fresh};

#[test]
fn the_browser_joins_the_account_nxs_holds_through_the_relay() {
    let f = Fresh::new("setup-browser");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let setup = &json(&out)["setup"];
    assert_eq!(setup["joined"], "browser", "{setup}");
    assert_eq!(setup["way"], "browser", "{setup}");
    let own = block_on(Engine::device_account_with(options(&f.base.join("data"))))
        .unwrap()
        .unwrap();
    assert_eq!(setup["account_identity"], own.as_str(), "{setup}");
    assert_eq!(
        *f.host.browser_paired.lock().unwrap(),
        Some(Ok(())),
        "the browser's wait did not complete"
    );
    let landed = f.host.landed.lock().unwrap().clone();
    assert_eq!(landed[0].0, 303, "{landed:?}");
    assert!(
        landed[0]
            .1
            .as_deref()
            .unwrap_or_default()
            .contains("step=pair"),
        "{landed:?}"
    );
    let members = f.nxs(&["member", "list", "--json"]);
    assert_eq!(members.code, 0, "{}", stdout(&members));
    assert_eq!(
        stdout(&members).matches("\"role\":\"owner\"").count(),
        2,
        "the browser holds the device's role: {}",
        stdout(&members)
    );
}

#[test]
fn no_invitation_reaches_the_backend_or_the_broker() {
    let f = Fresh::new("setup-browser-middle");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let state = f.fake.state.lock().unwrap();
    let seen = format!(
        "{:?}{:?}{:?}",
        state.requests, state.authorize, state.token_requests
    );
    assert!(
        !seen.contains("ncdb-invite"),
        "an invitation reached the fake: {seen}"
    );
    assert!(
        !seen.contains("ncdb-pair"),
        "an answer reached the fake: {seen}"
    );
}

#[test]
fn a_pair_request_that_breaks_the_signed_form_changes_nothing_and_the_loopback_keeps_listening() {
    // RFC 0012, "The signed messages": the loopback refuses a sig that does not hold, a message
    // signed for the other direction, another v and another run's state, each with 400.
    let f = Fresh::new("setup-browser-hmac");
    *f.host.forgeries.lock().unwrap() = vec!["sig", "dir", "v", "state"];

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let landed = f.host.landed.lock().unwrap().clone();
    let statuses: Vec<u16> = landed[1..].iter().map(|(status, _)| *status).collect();
    assert_eq!(statuses, [400, 400, 400, 400, 200], "{landed:?}");
    assert_eq!(*f.host.browser_paired.lock().unwrap(), Some(Ok(())));
}

#[test]
fn the_answer_to_the_callback_is_signed_for_the_page_as_the_contract_has_it() {
    let f = Fresh::new("setup-browser-form");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let landed = f.host.landed.lock().unwrap().clone();
    let location = landed[0].1.clone().unwrap_or_default();
    let (page, fragment) = location.split_once('#').unwrap();
    assert_eq!(page, f.fake.stage("staging").connect);
    let run = f.host.fragment();
    let (signed, given) = fragment.rsplit_once("&sig=").unwrap();
    assert_eq!(given, manufaktio::sig(&run["mac"], signed));
    let keys: Vec<&str> = signed
        .split('&')
        .map(|pair| pair.split('=').next().unwrap())
        .collect();
    assert_eq!(keys, ["v", "dir", "state", "step", "identity", "join"]);
    assert!(signed.starts_with(&format!(
        "v=1&dir=to-page&state={}&step=pair&",
        run["state"]
    )));
}

#[test]
fn connections_that_send_nothing_do_not_hold_up_the_callback_or_the_hand_off() {
    // The setup's loopback serves connections concurrently: three connections that send nothing,
    // opened before the callback and again before the hand-off, wait beside the browser's
    // requests instead of ahead of them.
    let f = Fresh::new("setup-browser-idle");
    f.host
        .idle
        .count
        .store(3, std::sync::atomic::Ordering::SeqCst);
    let started = std::time::Instant::now();

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    let took = started.elapsed();
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(
        f.host.browser_paired_within(Duration::from_secs(10)),
        Some(Ok(()))
    );
    assert!(
        took < Duration::from_secs(8),
        "the setup took {took:?} beside connections that send nothing"
    );
}

#[test]
fn many_connections_at_once_do_not_hold_up_the_callback_or_the_hand_off() {
    let f = Fresh::new("setup-browser-many");
    f.host.idle.count.store(24, Ordering::SeqCst);
    let started = Instant::now();

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    let took = started.elapsed();
    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(
        f.host.browser_paired_within(Duration::from_secs(10)),
        Some(Ok(()))
    );
    assert!(took < Duration::from_secs(8), "the setup took {took:?}");
    let open = f.host.idle.open_now();
    assert!(
        open <= 16,
        "the loopback kept {open} of 48 connections open"
    );
}

#[test]
fn a_request_that_never_finishes_is_closed() {
    let f = Fresh::new("setup-browser-drip");
    let closed: Arc<Mutex<Option<Duration>>> = Arc::default();
    let seen = Arc::clone(&closed);
    *f.host.before_open.lock().unwrap() = Some(Box::new(move |url: &str| {
        let port = url
            .split_once('#')
            .and_then(|(_, fragment)| {
                url::form_urlencoded::parse(fragment.as_bytes())
                    .find(|(key, _)| key == "port")
                    .map(|(_, port)| port.into_owned())
            })
            .unwrap();
        let seen = Arc::clone(&seen);
        thread::spawn(move || {
            let mut stream = TcpStream::connect(format!("127.0.0.1:{port}")).unwrap();
            let opened = Instant::now();
            let bytes = b"GET /".iter().chain(std::iter::repeat(&b'a'));
            for byte in bytes {
                if opened.elapsed() > Duration::from_secs(20) {
                    return;
                }
                if stream.write_all(&[*byte]).is_err() || !still_open(&stream) {
                    *seen.lock().unwrap() = Some(opened.elapsed());
                    return;
                }
                thread::sleep(Duration::from_millis(200));
            }
        });
    }));

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let started = Instant::now();
    while closed.lock().unwrap().is_none() && started.elapsed() < Duration::from_secs(20) {
        thread::sleep(Duration::from_millis(100));
    }
    let after = *closed.lock().unwrap();
    assert!(
        after.is_some_and(|after| after < Duration::from_secs(8)),
        "the loopback closed the connection after {after:?}"
    );
}

#[test]
fn a_hand_off_on_a_connection_opened_before_the_callback_is_served() {
    let f = Fresh::new("setup-browser-early");
    f.host.idle.early.store(true, Ordering::SeqCst);

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let landed = f.host.landed.lock().unwrap().clone();
    let statuses: Vec<u16> = landed[1..].iter().map(|(status, _)| *status).collect();
    assert_eq!(statuses, [200], "{landed:?}");
    assert_eq!(
        f.host.browser_paired_within(Duration::from_secs(10)),
        Some(Ok(()))
    );
}

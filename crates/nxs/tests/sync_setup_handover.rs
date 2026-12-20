//! The page hands the browser's invitation to the loopback with `fetch` (RFC 0012, "The browser
//! joins", "The request to the loopback", "What binds the run"; NXS-564): `POST /pair` with the
//! signed message as a `text/plain;charset=UTF-8` body, signed as the fallback's query is. The
//! loopback answers once the pairing ended, 200 when it paired, 400 when it refused the message,
//! 502 when the pairing failed, with `Access-Control-Allow-Origin` set to the stage's origin
//! exactly, `Vary: Origin`, and no `Access-Control-Allow-Credentials`. It answers a preflight with
//! 204, and refuses with 400 a request whose `Host` is not `127.0.0.1:<port>` and a `POST` whose
//! `Origin` is not the stage's, changing nothing and listening on.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/setup.rs"]
mod setup;
#[path = "common/terminal.rs"]
mod terminal;

use std::time::Duration;

use common::{json, stdout};
use manufaktio::{origin, Fetch, Fetched, Probe};
use setup::{enter, Fresh};

/// A run whose page hands over with `fetch`, after `probes`, carrying `instead` in place of the
/// browser's invitation when given.
fn fetching(test: &str, probes: Vec<Probe>, instead: Option<&'static str>) -> Fresh {
    let f = Fresh::new(test);
    *f.host.fetch.lock().unwrap() = Some(Fetch { probes, instead });
    f
}

fn fetched(f: &Fresh) -> Vec<Fetched> {
    f.host.fetched.lock().unwrap().clone()
}

fn stage_origin(f: &Fresh) -> String {
    origin(&f.fake.stage("staging").connect)
}

/// The answer carries the CORS headers for the stage's origin only.
fn for_the_stage_only(f: &Fresh, answer: &Fetched) {
    let header = |name: &str| answer.headers.get(name).map(String::as_str);
    assert_eq!(
        header("access-control-allow-origin"),
        Some(stage_origin(f).as_str()),
        "{answer:?}"
    );
    assert_eq!(header("vary"), Some("Origin"), "{answer:?}");
    assert_eq!(
        header("access-control-allow-credentials"),
        None,
        "{answer:?}"
    );
}

#[test]
fn the_page_hands_over_with_fetch_and_reads_the_answer_for_its_origin_only() {
    let f = fetching("handover-fetch", vec![], None);

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(json(&out)["setup"]["joined"], "browser");
    assert_eq!(*f.host.browser_paired.lock().unwrap(), Some(Ok(())));
    let answers = fetched(&f);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 200, "{answers:?}");
    for_the_stage_only(&f, &answers[0]);
}

#[test]
fn a_preflight_is_answered_with_204_for_the_stage_s_origin() {
    let f = fetching("handover-preflight", vec![Probe::Preflight], None);

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let answers = fetched(&f);
    let preflight = &answers[0];
    assert_eq!(preflight.status, 204, "{answers:?}");
    for_the_stage_only(&f, preflight);
    let header = |name: &str| preflight.headers.get(name).map(String::as_str);
    assert_eq!(header("access-control-allow-methods"), Some("POST"));
    assert_eq!(header("access-control-allow-headers"), Some("Content-Type"));
    assert_eq!(answers[1].status, 200, "{answers:?}");
    assert_eq!(*f.host.browser_paired.lock().unwrap(), Some(Ok(())));
}

#[test]
fn the_browser_s_wait_is_read_after_a_browser_that_records_it_late() {
    // NXS-581: the browser records what became of its wait on its own thread, which may end
    // after `nxs` exited; the test reads it only once the browser is done.
    let f = fetching("handover-late", vec![], None);
    *f.host.lag.lock().unwrap() = Duration::from_millis(500);

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(*f.host.browser_paired.lock().unwrap(), Some(Ok(())));
}

#[test]
fn another_origin_or_another_host_is_refused_and_the_loopback_keeps_listening() {
    let f = fetching(
        "handover-origin-host",
        vec![Probe::Origin, Probe::Host, Probe::HostTab],
        None,
    );

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let statuses: Vec<u16> = fetched(&f).iter().map(|a| a.status).collect();
    assert_eq!(statuses, [400, 400, 400, 200]);
    assert_eq!(*f.host.browser_paired.lock().unwrap(), Some(Ok(())));
}

#[test]
fn a_post_that_breaks_the_signed_form_is_refused_with_400_and_changes_nothing() {
    let forgeries = ["sig", "dir", "v", "state"].map(Probe::Forged).to_vec();
    let f = fetching("handover-forged", forgeries, None);

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let answers = fetched(&f);
    let statuses: Vec<u16> = answers.iter().map(|a| a.status).collect();
    assert_eq!(statuses, [400, 400, 400, 400, 200]);
    for answer in &answers {
        for_the_stage_only(&f, answer);
    }
    assert_eq!(*f.host.browser_paired.lock().unwrap(), Some(Ok(())));
}

#[test]
fn a_hand_over_without_an_invitation_is_refused_with_400() {
    let f = fetching("handover-none", vec![], Some(""));

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_ne!(out.code, 0, "{}\n{said}", stdout(&out));
    let answers = fetched(&f);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 400, "{answers:?}");
    for_the_stage_only(&f, &answers[0]);
}

#[test]
fn a_pairing_that_fails_is_answered_with_502() {
    let f = fetching("handover-failed", vec![], Some("no-invitation-at-all"));

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_ne!(out.code, 0, "{}\n{said}", stdout(&out));
    let answers = fetched(&f);
    assert_eq!(answers.len(), 1, "{answers:?}");
    assert_eq!(answers[0].status, 502, "{answers:?}");
    for_the_stage_only(&f, &answers[0]);
}

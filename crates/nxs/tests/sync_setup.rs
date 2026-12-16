//! `nxs sync` sets up sync when none is set up (RFC 0012, "The flow, in order"; NXS-536): in a
//! terminal, on a device with no relay of its own and no sign-in to manufakt.io, it offers the
//! stages of the build's ring in a menu, with the stage `nexus-flow.toml` names preselected,
//! prints "Press Enter to open the browser, or copy this URL" with manufakt.io's connect URL, and
//! on Enter opens it. The connect page sends the browser through the broker's authorization with
//! `nxs`'s PKCE challenge, back to `nxs`'s loopback, where `nxs` takes the code only with its own
//! state, exchanges it with its verifier, settles the account as `nxs sign-in` does, records the
//! stage in `device.toml` and in `nexus-flow.toml` when that names none, and syncs.
//!
//! The broker, the backend, the connect page, the browser and the key store are fakes
//! (`common/manufaktio.rs`); the relay is NoCentralDB's test relay behind a gate.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/terminal.rs"]
mod terminal;

use std::fs;
use std::io::{Read, Write};
use std::path::PathBuf;
use std::sync::Arc;

use common::{json, options, scratch, stdout};
use manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::relay::Relay;
use nxs::{Outcome, Terminal};
use terminal::{in_terminal, Person};

/// A repository `nxs init` set up, on a device with nothing set up for sync, and a fake
/// manufakt.io whose relay admits the device's account.
struct Fresh {
    base: PathBuf,
    repo: PathBuf,
    fake: Manufaktio,
    host: Arc<FakeHost>,
    _gate: Arc<Gate>,
    _relay: Arc<Relay>,
}

impl Fresh {
    fn new(test: &str) -> Fresh {
        let base = scratch(test);
        let repo = base.join("repo");
        let relay = Arc::new(Relay::admitting());
        let gate = Arc::new(Gate::start(&relay.url()));
        let fake = Manufaktio::with_gate(Known::Unknown, Arc::clone(&gate), Arc::clone(&relay));
        let host = FakeHost::on(&fake);
        let fresh = Fresh {
            base,
            repo,
            fake,
            host,
            _gate: gate,
            _relay: relay,
        };
        let init = fresh.nxs(&["init"]);
        assert_eq!(init.code, 0, "{}", stdout(&init));
        fresh
    }

    /// Runs `nxs <args>` with no terminal.
    fn nxs(&self, args: &[&str]) -> Outcome {
        let data = self.base.join("data");
        let argv = std::iter::once("nxs").chain(args.iter().copied());
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        nxs::run_hosted(host, argv, &self.repo, || Ok(options(&data)))
    }

    /// Runs `nxs <args>` in a terminal, where `person` answers each question, and returns the
    /// outcome with everything `nxs` wrote to the terminal.
    fn in_terminal(&self, args: &[&str], person: Person<'_>) -> (Outcome, String) {
        let data = self.base.join("data");
        let host: Arc<dyn nxs::manufaktio::Host> = self.host.clone();
        in_terminal(person, |stdin, out| {
            let argv = std::iter::once("nxs").chain(args.iter().copied());
            let terminal = Terminal::new(true, Some(100), |_| None);
            nxs::run_hosted_in_with_io(
                host,
                terminal,
                argv,
                &self.repo,
                || Ok(options(&data)),
                stdin,
                out,
            )
        })
    }

    fn toml(&self) -> String {
        fs::read_to_string(self.repo.join("nexus-flow.toml")).unwrap()
    }

    fn device_toml(&self) -> String {
        fs::read_to_string(options(&self.base.join("data")).data.settings()).unwrap_or_default()
    }
}

impl Drop for Fresh {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.base);
    }
}

/// A person who presses Enter at every question.
fn enter(_: &str) -> String {
    String::new()
}

/// The message of the error `out` printed.
fn message(out: &Outcome) -> String {
    json(out)["error"]["msg"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn sync_in_a_terminal_sets_up_sync_through_the_menu_the_connect_page_and_the_first_sync() {
    let f = Fresh::new("setup-first");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(said.contains("staging.manufakt.io"), "{said}");
    assert!(said.contains("manufakt.io (stable builds)"), "{said}");
    assert!(said.contains("Your own URL"), "{said}");
    assert!(
        said.contains("Not supported in this flow yet. `nxs sync --relay <url>` sets a relay without sign-in."),
        "{said}"
    );
    assert!(
        said.contains("Press Enter to open the browser, or copy this URL"),
        "{said}"
    );
    let printed = json(&out);
    assert_eq!(printed["sign_in"], "signed_in", "{printed}");
    assert_eq!(printed["unconfirmed"], 0, "{printed}");
    let setup = &printed["setup"];
    assert_eq!(setup["stage"], "staging", "{printed}");
    assert_eq!(setup["account"], "kept", "{printed}");
    assert_eq!(setup["stage_written"], true, "{printed}");
    assert_eq!(setup["rehomed"], serde_json::json!([]), "{printed}");
    assert!(
        f.toml().contains("[sync]\nstage = \"staging\""),
        "{}",
        f.toml()
    );
    assert!(f.device_toml().contains("stage = \"staging\""));
    assert!(f.host.refresh_token_of("staging").is_some());

    let later = f.nxs(&["sync", "--timeout", "30"]);
    assert_eq!(later.code, 0, "{}", stdout(&later));
    assert!(json(&later).get("setup").is_none(), "{}", stdout(&later));
}

#[test]
fn the_connect_url_carries_the_run_in_its_fragment_and_the_broker_gets_the_challenge() {
    let f = Fresh::new("setup-url");

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let opened = f.host.opened.lock().unwrap().clone();
    assert_eq!(opened.len(), 1, "{opened:?}");
    let connect = f.fake.stage("staging").connect;
    assert!(
        opened[0].starts_with(&format!("{connect}#v=1&")),
        "{opened:?}"
    );
    let fragment = f.host.fragment();
    for key in [
        "v",
        "state",
        "challenge",
        "port",
        "mac",
        "client",
        "version",
        "host",
    ] {
        assert!(fragment.contains_key(key), "{key} missing: {fragment:?}");
    }
    assert_eq!(fragment["client"], "nxs");
    assert_eq!(fragment["version"], env!("CARGO_PKG_VERSION"));
    assert_eq!(fragment["host"], "runner-7f3a");
    assert_eq!(fragment["state"].len(), 43);
    assert_eq!(fragment["mac"].len(), 43);
    let state = f.fake.state.lock().unwrap();
    assert_eq!(state.authorize[0]["code_challenge"], fragment["challenge"]);
    assert_eq!(state.authorize[0]["state"], fragment["state"]);
    let exchange = &state.token_requests[0];
    assert_eq!(exchange["grant_type"], "authorization_code");
    assert_eq!(
        exchange["redirect_uri"],
        format!("http://127.0.0.1:{}/callback", fragment["port"])
    );
    assert!(
        said.contains(&opened[0]),
        "the URL to copy is printed: {said}"
    );
}

#[test]
fn without_a_terminal_sync_with_nothing_set_up_says_to_run_it_in_a_terminal() {
    let f = Fresh::new("setup-no-terminal");

    let out = f.nxs(&["sync", "--timeout", "5"]);

    assert_ne!(out.code, 0);
    assert_eq!(
        json(&out)["error"]["kind"],
        "validation",
        "{}",
        stdout(&out)
    );
    let msg = message(&out);
    assert!(msg.contains("nxs sync in a terminal"), "{msg}");
    assert!(msg.contains("nxs sync --relay <url>"), "{msg}");
    assert!(f.host.opened.lock().unwrap().is_empty());
}

#[test]
fn sync_with_a_stage_and_no_terminal_needs_a_terminal() {
    let f = Fresh::new("setup-stage-no-terminal");

    let out = f.nxs(&["sync", "--stage", "staging"]);

    assert_eq!(
        json(&out)["error"]["kind"],
        "terminal_required",
        "{}",
        stdout(&out)
    );
}

#[test]
fn sync_with_a_stage_skips_the_menu() {
    let f = Fresh::new("setup-stage");

    let (out, said) = f.in_terminal(&["sync", "--stage", "prod", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(!said.contains("Your own URL"), "{said}");
    assert_eq!(json(&out)["setup"]["stage"], "prod");
}

#[test]
fn a_stage_outside_the_build_s_ring_is_refused_naming_the_stages_it_offers() {
    let f = Fresh::new("setup-ring");
    f.host.offer(&["staging"]);

    let (out, said) = f.in_terminal(&["sync", "--stage", "prod", "--json"], &enter);

    assert_eq!(
        json(&out)["error"]["kind"],
        "validation",
        "{}",
        stdout(&out)
    );
    assert!(message(&out).contains("staging"), "{}", message(&out));
    assert!(f.host.opened.lock().unwrap().is_empty(), "{said}");
}

#[test]
fn the_menu_marks_a_stage_the_build_does_not_offer_and_takes_only_offered_ones() {
    let f = Fresh::new("setup-ring-menu");
    f.host.offer(&["staging"]);

    let (out, said) = f.in_terminal(&["sync", "--json"], &|asked: &str| {
        // The person first picks prod, which a beta does not offer, then takes the default.
        match asked.contains("Your own URL") {
            true => "2".to_owned(),
            false => String::new(),
        }
    });

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(said.contains("not offered by this build"), "{said}");
    assert_eq!(json(&out)["setup"]["stage"], "staging");
}

#[test]
fn the_menu_preselects_the_stage_nexus_flow_toml_names_and_the_setup_keeps_it() {
    let f = Fresh::new("setup-preselect");
    let toml = format!("{}\n[sync]\nstage = \"prod\"\n", f.toml());
    fs::write(f.repo.join("nexus-flow.toml"), &toml).unwrap();

    let (out, said) = f.in_terminal(&["sync", "--json"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert_eq!(json(&out)["setup"]["stage"], "prod");
    assert_eq!(json(&out)["setup"]["stage_written"], false);
    assert_eq!(f.toml(), toml);
}

#[test]
fn sync_refuses_a_device_signed_in_to_another_stage_than_nexus_flow_toml_names() {
    let f = Fresh::new("setup-conflict");
    let (out, _) = f.in_terminal(&["sync", "--stage", "staging", "--json"], &enter);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    let toml = f.toml().replace("stage = \"staging\"", "stage = \"prod\"");
    fs::write(f.repo.join("nexus-flow.toml"), toml).unwrap();

    let out = f.nxs(&["sync", "--timeout", "5"]);

    assert_eq!(json(&out)["error"]["kind"], "conflict", "{}", stdout(&out));
    let msg = message(&out);
    assert!(msg.contains("staging") && msg.contains("prod"), "{msg}");
}

#[test]
fn a_callback_with_another_state_changes_nothing_and_the_loopback_keeps_listening() {
    let f = Fresh::new("setup-state");
    let host = Arc::clone(&f.host);
    let fake_base = f.fake.stage("staging").issuer.clone();

    let (out, said) = f.in_terminal(&["sync", "--json"], &|asked: &str| {
        if asked.contains("Press Enter to open the browser") {
            // Someone else reaches the loopback first, with a code and a state of their own.
            let port = asked
                .split("port=")
                .nth(1)
                .and_then(|rest| rest.split(['&', '\n']).next())
                .unwrap()
                .to_owned();
            // Its request is queued on the loopback before the browser's, so it is answered first.
            let mut stream =
                std::net::TcpStream::connect(("127.0.0.1", port.parse::<u16>().unwrap()))
                    .unwrap_or_else(|e| panic!("{e} at {fake_base}"));
            write!(
                stream,
                "GET /callback?code=stolen&state=not-the-run HTTP/1.1\r\nHost: 127.0.0.1\r\n\r\n"
            )
            .unwrap();
            let landed = Arc::clone(&host.landed);
            std::thread::spawn(move || {
                let mut answer = String::new();
                let _ = stream.read_to_string(&mut answer);
                let status = answer
                    .split(' ')
                    .nth(1)
                    .and_then(|s| s.parse().ok())
                    .unwrap_or(0);
                landed.lock().unwrap().push((status, None));
            });
        }
        String::new()
    });

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    let landed = f.host.landed.lock().unwrap().clone();
    assert!(
        landed.iter().any(|(status, _)| *status == 400),
        "{landed:?}"
    );
    let state = f.fake.state.lock().unwrap();
    assert!(
        state
            .token_requests
            .iter()
            .all(|r| r.get("code").map(String::as_str) != Some("stolen")),
        "a code with another state was exchanged"
    );
}

#[test]
fn sign_in_opens_the_connect_page_of_the_stage() {
    let f = Fresh::new("setup-sign-in");

    let out = f.nxs(&["sign-in", "--stage", "staging"]);

    assert_eq!(out.code, 0, "{}", stdout(&out));
    let opened = f.host.opened.lock().unwrap().clone();
    let connect = f.fake.stage("staging").connect;
    assert!(
        opened[0].starts_with(&format!("{connect}#v=1&")),
        "{opened:?}"
    );
}

#[test]
fn sign_in_signs_in_to_the_build_s_ring_unless_a_stage_is_given() {
    let f = Fresh::new("setup-sign-in-ring");
    f.host.offer(&["prod"]);

    let out = f.nxs(&["sign-in"]);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    assert_eq!(json(&out)["stage"], "prod");

    let refused = f.nxs(&["sign-in", "--stage", "staging"]);
    assert_eq!(json(&refused)["error"]["kind"], "validation");
}

#[test]
fn sync_whose_sign_in_lapsed_offers_a_new_sign_in_in_a_terminal() {
    let f = Fresh::new("setup-lapsed");
    let (out, _) = f.in_terminal(&["sync", "--stage", "staging", "--json"], &enter);
    assert_eq!(out.code, 0, "{}", stdout(&out));
    f.fake.revoke_refresh_tokens();
    f.fake.expire_access_tokens();

    let plain = f.nxs(&["sync", "--timeout", "5"]);
    assert_eq!(
        json(&plain)["error"]["kind"],
        "sign_in_required",
        "{}",
        stdout(&plain)
    );
    assert!(
        message(&plain).contains("nxs sync in a terminal"),
        "{}",
        message(&plain)
    );

    let opened = f.host.opened.lock().unwrap().len();
    let (out, said) = f.in_terminal(&["sync", "--json", "--timeout", "30"], &enter);

    assert_eq!(out.code, 0, "{}\n{said}", stdout(&out));
    assert!(
        said.contains("Press Enter to sign in again, or copy this URL"),
        "{said}"
    );
    assert!(!said.contains("Your own URL"), "no menu: {said}");
    assert_eq!(f.host.opened.lock().unwrap().len(), opened + 1);
    assert_eq!(json(&out)["sign_in"], "signed_in");
}

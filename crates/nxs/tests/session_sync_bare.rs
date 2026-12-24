//! A pm session's `nxs sync` in a checkout without `nexus-flow.toml`, after `nxs session
//! request-pairing` paired it on manufakt.io's page (RFC 0012, "What the session's `nxs sync`
//! does"; NXS-623): it takes the repository space the page added it to, by the checkout's origin,
//! writes `nexus-flow.toml` naming it with `[sync] stage` and `[sync] account`, and syncs, with no
//! question. `nxs session request-pairing --stage <stage>` names the stage the session signs in
//! to, so the link and the file carry it without a `nexus-flow.toml` holding only the stage.
//!
//! The page is played by the test, which adds the session with `Engine::add_session` from the
//! account's device; the broker, the backend and the relay's gate are fakes
//! (`common/manufaktio.rs`), in front of NoCentralDB's test relay. Every test of this file holds
//! [`env`] while it runs.

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;
#[path = "common/page.rs"]
mod page;
#[path = "common/session_sign_in.rs"]
mod session_sign_in;

use std::collections::BTreeMap;

use common::block_on;
use nexus_flow_facade::SpaceId;
use page::{
    device_in, following, fragment, listed_once, request_pairing, sign_on_the_page, ORIGIN, WAIT,
};
use serde_json::Value;
use session_sign_in::{env, error, ok, Setup};

/// The identity of the account the device in `base/account` holds, and the repository space its
/// `nexus-flow.toml` names. Its checkout gets the remote `origin` at [`ORIGIN`], which the device
/// writes into the space at its next sync, as the page writes it into a space it creates.
fn the_account(s: &Setup) -> (String, SpaceId) {
    let account = s.base.join("account");
    for args in [vec!["init", "-q"], vec!["remote", "add", "origin", ORIGIN]] {
        let out = std::process::Command::new("git")
            .arg("-C")
            .arg(&account)
            .args(&args)
            .output()
            .unwrap();
        assert!(out.status.success(), "git {args:?}: {out:?}");
    }
    let identity = ok(&common::nxs(&s.base, &account, &["account", "identity"]))
        ["account_identity"]
        .as_str()
        .unwrap()
        .to_owned();
    let text = std::fs::read_to_string(account.join("nexus-flow.toml")).unwrap();
    let value: toml::Value = text.parse().unwrap();
    let space = value["space"]["repository"]
        .as_str()
        .unwrap()
        .parse()
        .unwrap();
    (identity, space)
}

/// Runs `nxs session request-pairing <args>` in the setup's bare checkout while the test plays
/// the page: it signs the account, and the account's device challenges the session's request and
/// adds it to `space` with `Engine::add_session`. The session, which holds no sign-in, prints
/// `signed_in`, `waiting` and `challenged` to the page on the way. Gives the lines the page did
/// not take: `open` and `paired`.
fn paired_into(s: &Setup, args: &[&str], identity: &str, space: SpaceId) -> Vec<Value> {
    let mut device = device_in(s, &s.base.join("account"));
    block_on(device.sync(Some(WAIT))).unwrap();
    assert!(
        block_on(device.origin()).unwrap().is_some(),
        "the space holds the origin"
    );
    let _following = following(&mut device);
    let (outcome, lines) = request_pairing(s, args, |open, lines| {
        sign_on_the_page(s, open, identity);
        let signed_in = lines.recv_timeout(WAIT).expect("the signed_in line");
        assert_eq!(signed_in["state"], "signed_in", "{signed_in}");
        let waiting = lines.recv_timeout(WAIT).expect("the waiting line");
        assert_eq!(waiting["state"], "waiting", "{waiting}");
        let pending = listed_once(&device, 1);
        block_on(pending[0].challenge()).unwrap();
        let challenged = lines.recv_timeout(WAIT).expect("the challenged line");
        assert_eq!(challenged["state"], "challenged", "{challenged}");
        let words = &challenged["words"];
        let typed = [words[0].as_str().unwrap(), words[1].as_str().unwrap()];
        let link: BTreeMap<String, String> = fragment(open["pair_url"].as_str().unwrap())
            .into_iter()
            .collect();
        block_on(device.add_session(&pending[0], typed, space, &link["session"])).unwrap();
    });
    assert_eq!(outcome.code, 0, "{}", common::stdout(&outcome));
    assert_eq!(lines.last().unwrap()["state"], "paired", "{lines:?}");
    lines
}

/// The setup's `nexus-flow.toml`, parsed.
fn written(s: &Setup) -> toml::Value {
    let text = std::fs::read_to_string(s.repo.join("nexus-flow.toml"))
        .expect("nxs sync wrote nexus-flow.toml");
    text.parse().unwrap()
}

#[test]
fn a_paired_session_s_sync_in_a_bare_checkout_writes_nexus_flow_toml_and_syncs() {
    let _env = env();
    let s = Setup::bare_with_account("session-sync-bare", ORIGIN);
    s.fake.state.lock().unwrap().hold_take = true;
    let (identity, space) = the_account(&s);
    paired_into(&s, &["--timeout", "60"], &identity, space);
    assert!(!s.repo.join("nexus-flow.toml").exists());

    let synced = ok(&s.session(&["sync", "--timeout", "60"]));

    assert_eq!(
        synced["setup"]["space"]["id"],
        space.to_string().as_str(),
        "{synced}"
    );
    assert_eq!(synced["setup"]["space"]["how"], "found", "{synced}");
    let file = written(&s);
    assert_eq!(
        file["space"]["repository"].as_str(),
        Some(space.to_string().as_str())
    );
    assert_eq!(
        file["sync"]["stage"].as_str(),
        Some("prod"),
        "the stage the session signed in to: {file}"
    );
    assert_eq!(file["sync"]["account"].as_str(), Some(identity.as_str()));
    assert!(
        s.repo.join("AGENTS.md").exists(),
        "the steps nxs init would run"
    );
    let again = ok(&s.session(&["sync", "--timeout", "60"]));
    assert!(again.get("setup").is_none(), "{again}");
}

#[test]
fn a_session_s_sync_in_a_bare_checkout_before_it_holds_a_space_of_its_origin_writes_nothing() {
    let _env = env();
    let s = Setup::bare_with_account("session-sync-bare-unpaired", ORIGIN);

    let out = s.session(&["sync", "--timeout", "10"]);

    assert_eq!(out.code, 1, "{}", common::stdout(&out));
    assert!(!s.repo.join("nexus-flow.toml").exists());
}

#[test]
fn request_pairing_with_stage_signs_in_there_so_the_link_and_the_written_file_name_it() {
    let _env = env();
    // `nxs session start --role pm --pairing` in a bare checkout, and no `nxs sign-in --device`
    // before: one link signs the session in at the stage and pairs it.
    let s = Setup::bare_with_account("session-sync-bare-stage", ORIGIN);
    s.fake.state.lock().unwrap().hold_take = true;
    assert!(!s.repo.join("nexus-flow.toml").exists());
    assert!(!s.sign_in_keys().exists(), "no sign-in before");
    assert!(!s.member_toml().contains("staging"), "{}", s.member_toml());
    let (identity, space) = the_account(&s);

    let lines = paired_into(
        &s,
        &["--stage", "staging", "--timeout", "60"],
        &identity,
        space,
    );

    let states: Vec<&str> = lines.iter().map(|l| l["state"].as_str().unwrap()).collect();
    assert_eq!(
        states,
        ["open", "paired"],
        "one link signs in and pairs, signed_in, waiting and challenged on the way: {lines:?}"
    );
    let open = &lines[0];
    let pair_url = open["pair_url"].as_str().unwrap();
    let staging = s.fake.stage("staging").connect;
    assert!(
        pair_url.starts_with(&format!("{staging}/session#")),
        "{pair_url} on {staging}"
    );
    let link: BTreeMap<String, String> = fragment(pair_url).into_iter().collect();
    assert_eq!(
        Some(link["code"].as_str()),
        open["user_code"].as_str(),
        "the link carries the device code: {open}"
    );
    assert_eq!(
        s.fake.state.lock().unwrap().device_requests.len(),
        1,
        "one device code"
    );
    assert!(s.member_toml().contains("staging"), "{}", s.member_toml());
    ok(&s.session(&["sync", "--timeout", "60"]));
    assert_eq!(written(&s)["sync"]["stage"].as_str(), Some("staging"));
}

#[test]
fn request_pairing_with_a_stage_the_build_does_not_offer_is_validation_before_any_link() {
    let _env = env();
    let s = Setup::bare("session-stage-unknown", ORIGIN);

    let out = s.session(&["session", "request-pairing", "--stage", "nowhere"]);

    let err = error(&out);
    assert_eq!(err["kind"], "validation", "{err}");
    assert!(
        err["msg"]
            .as_str()
            .unwrap()
            .contains("\"nowhere\" is not a stage"),
        "{err}"
    );
    assert!(!common::stdout(&out).contains("pair_url"), "no link");
}

#[test]
fn request_pairing_with_another_stage_than_nexus_flow_toml_names_is_conflict_before_any_link() {
    let _env = env();
    let s = Setup::new("session-stage-other-file");
    let file = s.repo.join("nexus-flow.toml");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("[sync]"), "{text}");
    std::fs::write(&file, format!("{text}\n[sync]\nstage = \"staging\"\n")).unwrap();

    let out = s.session(&["session", "request-pairing", "--stage", "prod"]);

    let err = error(&out);
    assert_eq!(err["kind"], "conflict", "{err}");
    assert!(!common::stdout(&out).contains("pair_url"), "no link");
}

#[test]
fn request_pairing_with_another_stage_than_the_session_signed_in_to_is_conflict_before_any_link() {
    let _env = env();
    let s = Setup::bare("session-stage-other-sign-in", ORIGIN);
    ok(&s.session(&["sign-in", "--device", "--stage", "staging"]));
    ok(&s.session(&["sign-in", "--device", "--wait"]));

    let out = s.session(&["session", "request-pairing", "--stage", "prod"]);

    let err = error(&out);
    assert_eq!(err["kind"], "conflict", "{err}");
    assert!(!common::stdout(&out).contains("pair_url"), "no link");
}

//! The sign-in's refresh token is kept per data directory (NXS-583): two data directories signed
//! in to one stage, as a second `NXS_DATA_DIR` beside the machine's main one, each keep their own
//! refresh token in the key store. `nxs sync` in one renews its relay token with its own refresh
//! token, and `nxs sign-out` in one revokes and removes only its own, so the other stays signed
//! in.
//!
//! The broker, the backend, the relay and the key store are fakes (`common/manufaktio.rs`).

mod common;
#[path = "common/manufaktio.rs"]
mod manufaktio;

use std::collections::BTreeSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use common::{json, options, scratch, stderr, stdout};
use manufaktio::{FakeHost, Known, Manufaktio};
use nexus_flow_facade::testing::gate::Gate;
use nexus_flow_facade::testing::relay::Relay;
use nxs::manufaktio::SignInItem;
use nxs::Outcome;

/// Runs `nxs <args>` in `dir` with `host`, with the data directory `data`.
fn nxs(host: &Arc<FakeHost>, data: &Path, dir: &Path, args: &[&str]) -> Outcome {
    let data = data.to_path_buf();
    let argv = std::iter::once("nxs").chain(args.iter().copied());
    let host: Arc<dyn nxs::manufaktio::Host> = host.clone();
    nxs::run_hosted(host, argv, dir, || Ok(options(&data)))
}

/// Every refresh token in the host's key store.
fn kept(host: &FakeHost) -> BTreeSet<String> {
    host.keys.lock().unwrap().values().cloned().collect()
}

/// Two data directories under one base, the first with a repository and its space, on one
/// machine whose relay is the gate in front of an admitting test relay.
struct TwoDirs {
    base: PathBuf,
    repo: PathBuf,
    one: PathBuf,
    two: PathBuf,
    fake: Manufaktio,
    host: Arc<FakeHost>,
    _gate: Arc<Gate>,
    _relay: Arc<Relay>,
}

impl TwoDirs {
    fn new(test: &str) -> TwoDirs {
        let base = scratch(test);
        let relay = Arc::new(Relay::admitting());
        let gate = Arc::new(Gate::start(&relay.url()));
        let fake = Manufaktio::with_gate(Known::Unknown, Arc::clone(&gate), Arc::clone(&relay));
        let host = FakeHost::on(&fake);
        let dirs = TwoDirs {
            repo: base.join("repo"),
            one: base.join("one"),
            two: base.join("two"),
            base,
            fake,
            host,
            _gate: gate,
            _relay: relay,
        };
        let init = nxs(&dirs.host, &dirs.one, &dirs.repo, &["init"]);
        assert_eq!(init.code, 0, "{}", stdout(&init));
        dirs
    }

    /// Signs the data directory `data` in to the staging stage, and gives the refresh token it
    /// added to the key store.
    fn sign_in(&self, data: &Path) -> String {
        let before = kept(&self.host);
        let out = nxs(
            &self.host,
            data,
            &self.repo,
            &["sign-in", "--stage", "staging"],
        );
        assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
        let added: Vec<String> = kept(&self.host).difference(&before).cloned().collect();
        assert_eq!(added.len(), 1, "one new refresh token: {added:?}");
        added[0].clone()
    }
}

#[test]
fn two_data_directories_signed_in_to_one_stage_keep_separate_refresh_tokens() {
    let d = TwoDirs::new("sign-in-data-dirs-separate");
    let one = d.sign_in(&d.one);
    let two = d.sign_in(&d.two);

    assert_ne!(one, two);
    assert_eq!(kept(&d.host), BTreeSet::from([one.clone(), two.clone()]));
    let out = nxs(&d.host, &d.one, &d.repo, &["sync", "--timeout", "30"]);
    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    let renewed: Vec<String> = d
        .fake
        .token_requests_of("refresh_token")
        .iter()
        .filter_map(|request| request.get("refresh_token").cloned())
        .collect();
    assert!(!renewed.is_empty(), "the sync renewed its access token");
    assert!(
        renewed.iter().all(|token| *token == one),
        "the sync in the first data directory renews with its own refresh token"
    );
    fs::remove_dir_all(&d.base).unwrap();
}

#[test]
fn sign_out_in_one_data_directory_leaves_the_other_signed_in() {
    let d = TwoDirs::new("sign-in-data-dirs-sign-out");
    let one = d.sign_in(&d.one);
    let two = d.sign_in(&d.two);

    let out = nxs(&d.host, &d.one, &d.repo, &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    assert_eq!(json(&out), serde_json::json!({"stage": "staging"}));
    assert_eq!(d.fake.state.lock().unwrap().revoked, vec![one]);
    assert_eq!(kept(&d.host), BTreeSet::from([two]));
    let status = nxs(&d.host, &d.two, &d.repo, &["sync", "--status"]);
    assert_eq!(json(&status)["sign_in"], "signed_in", "{}", stdout(&status));
    fs::remove_dir_all(&d.base).unwrap();
}

/// The warning of a sign-out whose key store refuses the refresh token names the item of the
/// data directory it ran in, not the stage's alone.
#[test]
fn sign_out_names_the_key_store_item_of_its_own_data_directory() {
    let d = TwoDirs::new("sign-in-data-dirs-warning");
    d.sign_in(&d.two);
    d.host
        .refuses_key_store
        .store(true, std::sync::atomic::Ordering::SeqCst);

    let out = nxs(&d.host, &d.two, &d.repo, &["sign-out"]);

    assert_eq!(out.code, 0, "{} {}", stdout(&out), stderr(&out));
    let item = SignInItem::of("staging", &options(&d.two).data);
    assert!(
        item.account().starts_with("manufaktio-staging-"),
        "{item:?}"
    );
    let warning = stderr(&out);
    assert!(
        warning.contains(&format!("account {} ", item.account())),
        "{warning}"
    );
    fs::remove_dir_all(&d.base).unwrap();
}

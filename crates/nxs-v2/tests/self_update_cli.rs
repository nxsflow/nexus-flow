//! `nxs self-update [--channel beta|stable] [--check] [--json]` through the binary (NXS-355). Each
//! test runs a copy of `nxs` from a folder of its own, with the install's config folder in a
//! scratch folder (`NXF_CONFIG_DIR`, the seam v1's tests use; it wins over `$HOME`, whose
//! resolution `self_update_channel.rs` covers) and the updater on loopback (`NXF_BASE_URL`), so no
//! test reaches the network, the home of whoever runs it, or the binary under test.

mod self_update_support;

use std::path::{Path, PathBuf};
use std::process::{Command, Output};

use self_update_support::{scratch, sign, spawn, tar_gz, Offer};

/// A copy of the binary under test in `dir/bin/nxs`, so that an update could only ever replace the
/// copy.
fn installed_copy(dir: &Path) -> PathBuf {
    let bin = dir.join("bin");
    std::fs::create_dir_all(&bin).unwrap();
    let copy = bin.join("nxs");
    std::fs::copy(env!("CARGO_BIN_EXE_nxs-v2"), &copy).unwrap();
    copy
}

/// Runs `nxs self-update <args>` from the copy in `dir`, with the config folder at `dir/config`
/// and the updater at `base`.
fn self_update(dir: &Path, base: &str, args: &[&str]) -> Output {
    let mut command = Command::new(dir.join("bin").join("nxs"));
    command
        .arg("self-update")
        .args(args)
        .current_dir(dir)
        .env("NXF_CONFIG_DIR", dir.join("config"))
        .env("NXF_BASE_URL", base);
    // A copy written by one test thread can still be open for writing in a child another thread
    // forked meanwhile, and Linux then refuses to execute it ("text file busy") until that child
    // has exec'd: wait for it.
    for _ in 0..100 {
        match command.output() {
            Err(e) if e.raw_os_error() == Some(26) => {
                std::thread::sleep(std::time::Duration::from_millis(20))
            }
            result => return result.unwrap(),
        }
    }
    panic!("{} stayed busy", dir.join("bin/nxs").display())
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is JSON ({e}): {:?} / {:?}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

fn stored(dir: &Path) -> Option<String> {
    std::fs::read_to_string(dir.join("config/config.toml")).ok()
}

#[test]
fn a_check_on_a_fresh_install_reports_the_stable_channel() {
    let dir = scratch("cli-default");
    installed_copy(&dir);
    let server = spawn(Offer::Nothing);
    let out = self_update(&dir, &server.base, &["--check", "--json"]);
    assert!(out.status.success(), "{out:?}");
    let v = json(&out);
    assert_eq!(v["status"], "up-to-date", "{v}");
    assert_eq!(v["channel"], "stable", "{v}");
    assert_eq!(v["current_version"], env!("CARGO_PKG_VERSION"), "{v}");
    assert!(server.requests()[0].contains("channel=stable"));
}

#[test]
fn the_chosen_channel_is_stored_in_the_config_folder_and_reused() {
    let dir = scratch("cli-stored");
    installed_copy(&dir);
    let server = spawn(Offer::Nothing);

    let first = self_update(
        &dir,
        &server.base,
        &["--channel", "beta", "--check", "--json"],
    );
    assert!(first.status.success(), "{first:?}");
    assert_eq!(json(&first)["channel"], "beta");
    let config = stored(&dir).expect("the channel is stored in the config folder's config.toml");
    assert!(config.contains("channel = \"beta\""), "{config}");

    let again = self_update(&dir, &server.base, &["--check", "--json"]);
    assert_eq!(json(&again)["channel"], "beta");
    let requests = server.requests();
    assert!(requests[1].contains("channel=beta"), "{requests:?}");
}

#[test]
fn an_offer_is_reported_by_a_check_without_installing() {
    let dir = scratch("cli-offer");
    let copy = installed_copy(&dir);
    let before = std::fs::read(&copy).unwrap();
    let signed = sign(tar_gz(&[("nxs", b"#!/new")]));
    let server = spawn(Offer::Release {
        version: "9.9.9".into(),
        tarball: signed.tarball,
        sha256: signed.sha256,
        signature: signed.signature,
    });
    let out = self_update(&dir, &server.base, &["--check"]);
    assert!(out.status.success(), "{out:?}");
    let v = json(&out);
    assert_eq!(v["status"], "update-available", "{v}");
    assert_eq!(v["latest_version"], "9.9.9", "{v}");
    assert_eq!(std::fs::read(&copy).unwrap(), before);
}

#[test]
fn an_alpha_channel_is_refused_and_nothing_is_stored() {
    let dir = scratch("cli-alpha");
    installed_copy(&dir);
    let server = spawn(Offer::Nothing);
    for channel in ["alpha", "nightly"] {
        let out = self_update(&dir, &server.base, &["--channel", channel, "--json"]);
        assert_eq!(out.status.code(), Some(1), "{out:?}");
        let v = json(&out);
        assert_eq!(v["error"]["kind"], "validation", "{v}");
        let msg = v["error"]["msg"].as_str().unwrap();
        assert!(msg.contains("beta") && msg.contains("stable"), "{msg}");
    }
    assert_eq!(stored(&dir), None, "a refused channel is never stored");
    assert!(server.requests().is_empty(), "the updater was never asked");
}

#[test]
fn an_update_without_an_embedded_key_is_refused_and_the_binary_stays() {
    // Test builds carry no minisign key, as a local build does not: the update must fail closed.
    let dir = scratch("cli-no-key");
    let copy = installed_copy(&dir);
    let before = std::fs::read(&copy).unwrap();
    let signed = sign(tar_gz(&[("nxs", b"#!/new")]));
    let server = spawn(Offer::Release {
        version: "9.9.9".into(),
        tarball: signed.tarball,
        sha256: signed.sha256,
        signature: signed.signature,
    });
    let out = self_update(&dir, &server.base, &["--json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    let v = json(&out);
    assert_eq!(v["error"]["kind"], "verification", "{v}");
    assert_eq!(
        std::fs::read(&copy).unwrap(),
        before,
        "the binary is untouched"
    );
    assert!(
        server.requests().iter().all(|r| r.starts_with("/updater")),
        "nothing was downloaded: {:?}",
        server.requests()
    );
}

#[test]
fn an_unreachable_updater_is_an_io_error_and_never_up_to_date() {
    let dir = scratch("cli-unreachable");
    installed_copy(&dir);
    let out = self_update(&dir, "http://127.0.0.1:9", &["--check", "--json"]);
    assert_eq!(out.status.code(), Some(1), "{out:?}");
    assert_eq!(json(&out)["error"]["kind"], "io");
}

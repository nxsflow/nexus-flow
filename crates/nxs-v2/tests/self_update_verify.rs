//! `nxs self-update`'s update at the library seam (NXS-355): the release is checked against its
//! SHA-256 and its minisign signature, and the binary is replaced only when both hold. Without a
//! public key, with a wrong signature, a wrong digest or a download from another origin, the update
//! is refused and the installed binary stays as it was (fail-closed, as in v1). An alpha is never
//! offered. The updater runs on loopback, so no test reaches the network.

mod self_update_support;

use std::path::Path;

use nxs_v2::self_update::{verify_artifact, Channel, Report, UpdateError, Updater};
use self_update_support::{scratch, sha256_hex, sign, spawn, tar_gz, Offer};

const INSTALLED: &[u8] = b"#!/installed nxs";
const NEW: &[u8] = b"#!/the new nxs";

/// An updater client for `base`, with its config and install folders under `dir`, the installed
/// binary in place, and `public_key` as the key compiled into the binary.
fn updater(base: &str, dir: &Path, public_key: Option<String>) -> Updater {
    let install_dir = dir.join("bin");
    std::fs::create_dir_all(&install_dir).unwrap();
    std::fs::write(install_dir.join("nxs"), INSTALLED).unwrap();
    Updater {
        base_url: base.to_owned(),
        config_dir: dir.join("config"),
        install_dir,
        public_key,
        current_version: "0.700.0".to_owned(),
    }
}

fn installed(dir: &Path) -> Vec<u8> {
    std::fs::read(dir.join("bin").join("nxs")).unwrap()
}

fn offer(version: &str, signed: &self_update_support::Signed) -> Offer {
    Offer::Release {
        version: version.to_owned(),
        tarball: signed.tarball.clone(),
        sha256: signed.sha256.clone(),
        signature: signed.signature.clone(),
    }
}

#[test]
fn a_release_with_a_matching_digest_and_signature_verifies() {
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    verify_artifact(
        &signed.tarball,
        &signed.sha256,
        &signed.signature,
        Some(&signed.public_key),
    )
    .unwrap();
}

#[test]
fn without_a_public_key_nothing_verifies() {
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let refused =
        verify_artifact(&signed.tarball, &signed.sha256, &signed.signature, None).unwrap_err();
    assert!(matches!(refused, UpdateError::NoKey), "{refused:?}");
}

#[test]
fn a_wrong_digest_is_refused() {
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let refused = verify_artifact(
        &signed.tarball,
        &"00".repeat(32),
        &signed.signature,
        Some(&signed.public_key),
    )
    .unwrap_err();
    assert!(
        matches!(refused, UpdateError::Sha256Mismatch { .. }),
        "{refused:?}"
    );
}

#[test]
fn a_tampered_release_is_refused_even_with_its_own_digest() {
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let mut tampered = signed.tarball.clone();
    let last = tampered.len() - 1;
    tampered[last] ^= 0xff;
    let refused = verify_artifact(
        &tampered,
        &sha256_hex(&tampered),
        &signed.signature,
        Some(&signed.public_key),
    )
    .unwrap_err();
    assert!(matches!(refused, UpdateError::Signature(_)), "{refused:?}");
}

#[test]
fn a_release_signed_with_another_key_is_refused() {
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let other = sign(tar_gz(&[("nxs", NEW)]));
    let refused = verify_artifact(
        &signed.tarball,
        &signed.sha256,
        &signed.signature,
        Some(&other.public_key),
    )
    .unwrap_err();
    assert!(matches!(refused, UpdateError::Signature(_)), "{refused:?}");
}

#[test]
fn a_verified_release_replaces_the_installed_binary() {
    let dir = scratch("verify-installs");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(offer("0.700.1", &signed));
    let client = updater(&server.base, &dir, Some(signed.public_key.clone()));

    let report = client.run(Some(Channel::Beta), false).unwrap();
    assert_eq!(
        report,
        Report::Updated {
            previous_version: "0.700.0".into(),
            new_version: "0.700.1".into(),
            channel: Channel::Beta,
        }
    );
    assert_eq!(installed(&dir), NEW);
    assert!(
        server.requests()[0].contains("channel=beta"),
        "{:?}",
        server.requests()
    );
}

#[test]
fn without_a_public_key_the_update_is_refused_before_any_download() {
    let dir = scratch("verify-no-key");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(offer("0.700.1", &signed));
    let client = updater(&server.base, &dir, None);

    let refused = client.run(None, false).unwrap_err();
    assert!(matches!(refused, UpdateError::NoKey), "{refused:?}");
    assert_eq!(
        installed(&dir),
        INSTALLED,
        "the installed binary is untouched"
    );
    assert!(
        server.requests().iter().all(|r| r.starts_with("/updater")),
        "nothing was downloaded: {:?}",
        server.requests()
    );
}

#[test]
fn a_release_signed_with_another_key_leaves_the_binary_untouched() {
    let dir = scratch("verify-other-key");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let other = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(offer("0.700.1", &signed));
    let client = updater(&server.base, &dir, Some(other.public_key));

    let refused = client.run(None, false).unwrap_err();
    assert!(matches!(refused, UpdateError::Signature(_)), "{refused:?}");
    assert_eq!(installed(&dir), INSTALLED);
}

#[test]
fn a_wrong_digest_from_the_updater_leaves_the_binary_untouched() {
    let dir = scratch("verify-bad-digest");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(Offer::Release {
        version: "0.700.1".into(),
        tarball: signed.tarball.clone(),
        sha256: "00".repeat(32),
        signature: signed.signature.clone(),
    });
    let client = updater(&server.base, &dir, Some(signed.public_key));

    let refused = client.run(None, false).unwrap_err();
    assert!(
        matches!(refused, UpdateError::Sha256Mismatch { .. }),
        "{refused:?}"
    );
    assert_eq!(installed(&dir), INSTALLED);
}

#[test]
fn a_download_from_another_origin_is_refused() {
    let dir = scratch("verify-origin");
    let server = spawn(Offer::Elsewhere {
        version: "0.700.1".into(),
    });
    let client = updater(&server.base, &dir, Some(sign(Vec::new()).public_key));

    let refused = client.run(None, false).unwrap_err();
    assert!(
        matches!(refused, UpdateError::UntrustedOrigin { .. }),
        "{refused:?}"
    );
    assert_eq!(installed(&dir), INSTALLED);
}

#[test]
fn an_alpha_offered_by_the_updater_is_never_taken() {
    let dir = scratch("verify-alpha");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(offer("0.701.0-alpha.1", &signed));
    let client = updater(&server.base, &dir, Some(signed.public_key.clone()));

    for channel in [Channel::Beta, Channel::Stable] {
        let report = client.run(Some(channel), false).unwrap();
        assert!(matches!(report, Report::UpToDate { .. }), "{report:?}");
    }
    assert_eq!(installed(&dir), INSTALLED);
    assert!(
        server.requests().iter().all(|r| r.starts_with("/updater")),
        "an alpha is never downloaded: {:?}",
        server.requests()
    );
}

#[test]
fn a_beta_is_taken_on_the_beta_channel_and_never_on_stable() {
    let dir = scratch("verify-beta");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(offer("0.701.0-beta.1", &signed));
    let client = updater(&server.base, &dir, Some(signed.public_key.clone()));

    let stable = client.run(Some(Channel::Stable), true).unwrap();
    assert!(matches!(stable, Report::UpToDate { .. }), "{stable:?}");

    let beta = client.run(Some(Channel::Beta), true).unwrap();
    assert!(
        matches!(&beta, Report::Available { latest_version, .. } if latest_version == "0.701.0-beta.1"),
        "{beta:?}"
    );
}

#[test]
fn a_check_reports_the_offer_and_changes_nothing() {
    let dir = scratch("verify-check");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    let server = spawn(offer("0.700.1", &signed));
    let client = updater(&server.base, &dir, None);

    let report = client.run(None, true).unwrap();
    assert!(
        matches!(&report, Report::Available { latest_version, channel: Channel::Stable, .. } if latest_version == "0.700.1"),
        "{report:?}"
    );
    assert_eq!(installed(&dir), INSTALLED);
}

#[test]
fn nothing_newer_is_up_to_date() {
    let dir = scratch("verify-nothing");
    let server = spawn(Offer::Nothing);
    let client = updater(&server.base, &dir, None);
    let report = client.run(None, false).unwrap();
    assert_eq!(
        report,
        Report::UpToDate {
            current_version: "0.700.0".into(),
            channel: Channel::Stable,
        }
    );
}

#[test]
fn an_older_or_equal_release_is_never_installed() {
    let dir = scratch("verify-downgrade");
    let signed = sign(tar_gz(&[("nxs", NEW)]));
    for version in ["0.700.0", "0.699.9", "0.700.0-beta.3"] {
        let server = spawn(offer(version, &signed));
        let client = updater(&server.base, &dir, Some(signed.public_key.clone()));
        let report = client.run(Some(Channel::Beta), false).unwrap();
        assert!(
            matches!(report, Report::UpToDate { .. }),
            "{version}: {report:?}"
        );
    }
    assert_eq!(installed(&dir), INSTALLED);
}

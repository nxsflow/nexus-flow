//! The device member's own settings (RFC 0001, "Sync", **One relay per member database.**): the
//! relay it syncs through lives in the data directory, never in `nexus-flow.toml`, since which
//! relay a machine syncs through is the machine's choice. Only a `ws://` or `wss://` URL is a
//! relay's, as NoCentralDB opens no other.

mod common;

use std::fs;

use common::{data_dir, scratch};
use nexus_flow_store::device::{
    read_admission, Admission, AdmissionOutcome, DeviceSettings, Manufaktio, RelayUrl, SignIn,
};
use nexus_flow_store::sync::record_admission;

#[test]
fn a_fresh_data_directory_has_no_relay_and_never_synced() {
    let base = scratch("settings-fresh");
    let data = data_dir(&base.join("data"));

    let settings = DeviceSettings::read(&data).unwrap();

    assert_eq!(settings, DeviceSettings::default());
    assert_eq!(settings.relay, None);
    assert_eq!(settings.synced_at, None);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_relay_written_is_read_back_from_the_data_directory() {
    let base = scratch("settings-relay");
    let data = data_dir(&base.join("data"));
    let relay: RelayUrl = "wss://relay.example.org/team".parse().unwrap();

    let settings = DeviceSettings {
        relay: Some(relay.clone()),
        synced_at: Some(1_795_000_000),
        manufaktio: None,
    };
    settings.write(&data).unwrap();

    assert!(data.settings().starts_with(data.root()));
    assert_eq!(DeviceSettings::read(&data).unwrap(), settings);
    assert_eq!(relay.as_str(), "wss://relay.example.org/team");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn only_a_ws_or_wss_url_is_a_relay() {
    assert!("ws://127.0.0.1:4000".parse::<RelayUrl>().is_ok());
    assert!("wss://relay.example.org".parse::<RelayUrl>().is_ok());
    for text in [
        "",
        "https://relay.example.org",
        "relay.example.org",
        "wss://",
        "ws://",
    ] {
        let refused = text.parse::<RelayUrl>().unwrap_err();
        assert!(refused.to_string().contains("ws://"), "{text:?}: {refused}");
    }
}

#[test]
fn a_settings_file_with_an_unknown_key_is_refused() {
    let base = scratch("settings-unknown");
    let data = data_dir(&base.join("data"));
    data.open().unwrap();
    fs::write(
        data.settings(),
        "relay = \"wss://r.example.org\"\ncolour = \"red\"\n",
    )
    .unwrap();

    let refused = DeviceSettings::read(&data).unwrap_err();

    assert!(refused.to_string().contains("colour"), "{refused}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_manufaktio_stage_and_the_last_renewal_are_read_back_from_device_toml() {
    let base = scratch("settings-manufaktio");
    let data = data_dir(&base.join("data"));
    let settings = DeviceSettings {
        relay: None,
        synced_at: None,
        manufaktio: Some(Manufaktio {
            stage: "staging".to_owned(),
            sign_in: Some(SignIn::Required),
            signed_in_until: None,
        }),
    };

    settings.write(&data).unwrap();
    let text = fs::read_to_string(data.settings()).unwrap();

    assert!(text.contains("[manufaktio]"), "{text}");
    assert!(text.contains("stage = \"staging\""), "{text}");
    assert!(text.contains("sign_in = \"required\""), "{text}");
    assert_eq!(DeviceSettings::read(&data).unwrap(), settings);
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_sign_in_state_nxs_does_not_know_is_refused() {
    let base = scratch("settings-sign-in-unknown");
    let data = data_dir(&base.join("data"));
    data.open().unwrap();
    fs::write(
        data.settings(),
        "[manufaktio]\nstage = \"prod\"\nsign_in = \"maybe\"\n",
    )
    .unwrap();

    let err = DeviceSettings::read(&data).unwrap_err();

    assert!(err.to_string().contains("sign_in"), "{err}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn a_session_sign_in_keeps_signed_in_until_in_member_toml() {
    let base = scratch("settings-signed-in-until");
    let file = base.join("member.toml");
    let settings = DeviceSettings {
        relay: Some("wss://sync.staging.manufakt.io/".parse().unwrap()),
        synced_at: None,
        manufaktio: Some(Manufaktio {
            stage: "staging".to_owned(),
            sign_in: None,
            signed_in_until: Some(1_797_000_000),
        }),
    };

    settings.write_file(&file).unwrap();
    let text = fs::read_to_string(&file).unwrap();

    assert!(text.contains("signed_in_until = 1797000000"), "{text}");
    assert_eq!(DeviceSettings::read_file(&file).unwrap(), settings);
    assert_eq!(settings.signed_in_until(), Some(1_797_000_000));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn signed_in_until_must_be_a_whole_number_of_seconds() {
    let base = scratch("settings-signed-in-until-bad");
    let file = base.join("member.toml");
    fs::write(
        &file,
        "[manufaktio]\nstage = \"prod\"\nsigned_in_until = \"tomorrow\"\n",
    )
    .unwrap();

    let err = DeviceSettings::read_file(&file).unwrap_err();

    assert!(err.to_string().contains("signed_in_until"), "{err}");
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn the_last_admission_call_goes_into_a_file_of_its_own_beside_device_toml() {
    let base = scratch("settings-admission");
    let data = data_dir(&base.join("data"));
    let settings = DeviceSettings {
        relay: None,
        synced_at: None,
        manufaktio: Some(Manufaktio {
            stage: "staging".to_owned(),
            sign_in: Some(SignIn::SignedIn),
            signed_in_until: None,
        }),
    };
    settings.write(&data).unwrap();
    let before = fs::read_to_string(data.settings()).unwrap();
    let refused = Admission {
        outcome: AdmissionOutcome::Refused,
        status: Some(503),
        error: Some("Unavailable".to_owned()),
    };

    record_admission(&data, refused.clone());

    // NXS-502: device.toml stays as an older nxs reads it.
    assert_eq!(fs::read_to_string(data.settings()).unwrap(), before);
    let file = data.root().join("admission.toml");
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.contains("outcome = \"refused\""), "{text}");
    assert!(text.contains("status = 503"), "{text}");
    assert!(text.contains("error = \"Unavailable\""), "{text}");
    assert_eq!(read_admission(&file), Some(refused));
    fs::remove_dir_all(&base).unwrap();
}

#[test]
fn an_admission_file_that_is_missing_or_unreadable_is_no_admission_and_no_error() {
    let base = scratch("settings-admission-bad");
    let file = base.join("admission.toml");

    let missing = read_admission(&file);
    fs::write(&file, "outcome = \"maybe\"\n").unwrap();
    let unknown = read_admission(&file);
    fs::write(&file, "not toml [").unwrap();
    let broken = read_admission(&file);

    assert_eq!(missing, None);
    assert_eq!(unknown, None);
    assert_eq!(broken, None);
    fs::remove_dir_all(&base).unwrap();
}

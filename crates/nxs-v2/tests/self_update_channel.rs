//! `nxs self-update`'s channel at the library seam (NXS-355, decided in NXS-350): the updater knows
//! `beta` and `stable` only, an explicit channel is stored for the install and reused, and every
//! other channel, an alpha above all, is refused. Each test names its own config folder, so no test
//! reads or writes the home of whoever runs it.

mod self_update_support;

use std::ffi::OsString;
use std::path::PathBuf;

use nxs_v2::self_update::{config_dir, install_identity, Channel};
use self_update_support::scratch;

#[test]
fn the_updater_knows_beta_and_stable_and_refuses_every_other_channel() {
    assert_eq!("beta".parse::<Channel>().unwrap(), Channel::Beta);
    assert_eq!("stable".parse::<Channel>().unwrap(), Channel::Stable);
    for other in ["alpha", "nightly", "Beta", "", " stable"] {
        let refused = other.parse::<Channel>().unwrap_err();
        let text = refused.to_string();
        assert!(
            text.contains("beta") && text.contains("stable"),
            "the refusal of {other:?} names the two channels: {text}"
        );
    }
}

#[test]
fn an_install_without_a_chosen_channel_is_on_stable() {
    let dir = scratch("channel-default");
    let install = install_identity(&dir, None).unwrap();
    assert_eq!(install.channel, Channel::Stable);
}

#[test]
fn a_chosen_channel_is_stored_and_reused_by_the_next_run() {
    let dir = scratch("channel-stored");
    let first = install_identity(&dir, Some(Channel::Beta)).unwrap();
    assert_eq!(first.channel, Channel::Beta);

    let stored = std::fs::read_to_string(dir.join("config.toml")).unwrap();
    assert!(stored.contains("channel = \"beta\""), "{stored}");

    let again = install_identity(&dir, None).unwrap();
    assert_eq!(again.channel, Channel::Beta, "the stored channel is reused");
    assert_eq!(
        again.machine_id, first.machine_id,
        "the machine id is minted once"
    );

    let back = install_identity(&dir, Some(Channel::Stable)).unwrap();
    assert_eq!(back.channel, Channel::Stable);
    assert_eq!(
        install_identity(&dir, None).unwrap().channel,
        Channel::Stable
    );
}

#[test]
fn a_stored_alpha_from_v1_is_never_used_and_the_install_falls_back_to_stable() {
    // v1 knew a third ring, `alpha`, and wrote it to the same file; v2 never offers an alpha.
    let dir = scratch("channel-v1-alpha");
    std::fs::write(
        dir.join("config.toml"),
        "channel = \"alpha\"\nmachine_id = \"01kexisting\"\n",
    )
    .unwrap();
    let install = install_identity(&dir, None).unwrap();
    assert_eq!(install.channel, Channel::Stable);
    assert_eq!(install.machine_id, "01kexisting", "v1's machine id is kept");
}

#[test]
fn a_stored_beta_from_v1_carries_over() {
    let dir = scratch("channel-v1-beta");
    std::fs::write(
        dir.join("config.toml"),
        "channel = \"beta\"\nmachine_id = \"01kexisting\"\nmigration_hint_shown = true\n",
    )
    .unwrap();
    assert_eq!(install_identity(&dir, None).unwrap().channel, Channel::Beta);
    let kept = std::fs::read_to_string(dir.join("config.toml")).unwrap();
    assert!(
        kept.contains("migration_hint_shown"),
        "v1's other keys stay: {kept}"
    );
}

#[test]
fn the_config_folder_is_v1s_under_the_home_the_environment_names() {
    let env = |vars: &'static [(&'static str, &'static str)]| {
        move |name: &str| {
            vars.iter()
                .find(|(k, _)| *k == name)
                .map(|(_, v)| OsString::from(v))
        }
    };
    assert_eq!(
        config_dir(env(&[("HOME", "/home/u")])),
        Some(PathBuf::from("/home/u/.config/nxf"))
    );
    assert_eq!(
        config_dir(env(&[("HOME", "/home/u"), ("XDG_CONFIG_HOME", "/x")])),
        Some(PathBuf::from("/x/nxf"))
    );
    assert_eq!(
        config_dir(env(&[("HOME", "/home/u"), ("NXF_CONFIG_DIR", "/c")])),
        Some(PathBuf::from("/c"))
    );
    assert_eq!(config_dir(env(&[("HOME", "")])), None);
}

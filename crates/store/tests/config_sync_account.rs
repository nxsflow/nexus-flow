//! `[sync] account` in `nexus-flow.toml` (NXS-575): the identity of the person's account, 64
//! lowercase hex digits, which the owner commits so that an agent session seals its pairing
//! request to that account only, never to one the sign-in names. A value that is not 64 lowercase
//! hex digits is refused, never guessed at.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::Path;

use nexus_flow_store::config::{AccountWrite, Config, Problem};
use nexus_flow_store::repo_root::RepoRoot;

const FILE: &str = "/work/repo/nexus-flow.toml";

/// A generated identity, 64 lowercase hex digits, from the standard library's random hash keys.
fn identity() -> String {
    (0..4)
        .map(|_| format!("{:016x}", RandomState::new().build_hasher().finish()))
        .collect()
}

fn with_account(account: &str) -> String {
    format!("format = 1\n\n[space]\nrepository = \"sp_r\"\n\n[sync]\nstage = \"staging\"\naccount = \"{account}\"\n")
}

#[test]
fn a_file_with_a_sync_account_names_it() {
    let account = identity();
    let config = Config::parse(&with_account(&account), Path::new(FILE))
        .expect("the account is a key of format 1");
    assert_eq!(config.account.as_deref(), Some(account.as_str()));
    assert_eq!(config.stage.as_deref(), Some("staging"));
    assert_eq!(
        Config::parse(&config.to_toml(), Path::new(FILE)),
        Ok(config)
    );
}

#[test]
fn a_file_without_one_names_no_account() {
    let config = Config::new("sp_r");
    assert_eq!(config.account, None);
    assert!(
        !config.to_toml().contains("account"),
        "{}",
        config.to_toml()
    );
}

#[test]
fn an_account_that_is_not_64_lowercase_hex_digits_is_refused() {
    let account = identity();
    for wrong in [
        account[..63].to_owned(),
        format!("{account}0"),
        account.to_uppercase(),
        format!("{}g", &account[..63]),
    ] {
        let err = Config::parse(&with_account(&wrong), Path::new(FILE)).unwrap_err();
        assert_eq!(
            err.problem,
            Problem::NotAnIdentity {
                key: "sync.account"
            },
            "{wrong}"
        );
    }
}

/// A scratch folder for one test of the writes below.
fn scratch(name: &str) -> std::path::PathBuf {
    let dir =
        std::env::temp_dir().join(format!("nxs-config-account-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn the_account_is_appended_to_a_file_without_a_sync_table_and_leaves_the_rest_as_it_was() {
    let dir = scratch("append");
    let file = dir.join("nexus-flow.toml");
    let existing = "# the team's own words\nformat = 1\n\n[space]\nrepository = \"sp_team\"\n";
    std::fs::write(&file, existing).unwrap();
    let root = RepoRoot::find(&dir).unwrap();
    let account = identity();

    let written = Config::write_account(&root, &account).expect("the account is written");

    assert_eq!(written, AccountWrite::Written);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(existing), "{text}");
    assert_eq!(Config::read(&root).unwrap().account, Some(account));
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_account_joins_the_sync_table_that_names_the_stage() {
    let dir = scratch("beside-stage");
    let file = dir.join("nexus-flow.toml");
    let existing =
        "format = 1\n\n[space]\nrepository = \"sp_team\"\n\n[sync]\nstage = \"staging\"\n\n[git]\nbase = \"develop\"\n";
    std::fs::write(&file, existing).unwrap();
    let root = RepoRoot::find(&dir).unwrap();
    let account = identity();

    let written = Config::write_account(&root, &account).expect("the account is written");

    assert_eq!(written, AccountWrite::Written);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(
        text.contains(&format!(
            "[sync]\nstage = \"staging\"\naccount = \"{account}\"\n\n[git]"
        )),
        "{text}"
    );
    let config = Config::read(&root).unwrap();
    assert_eq!(config.account, Some(account));
    assert_eq!(config.stage.as_deref(), Some("staging"));
    assert_eq!(config.base, "develop");
    std::fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_same_account_is_left_as_it_was_and_another_is_never_overwritten() {
    let dir = scratch("keep");
    let file = dir.join("nexus-flow.toml");
    let account = identity();
    let existing = with_account(&account);
    std::fs::write(&file, &existing).unwrap();
    let root = RepoRoot::find(&dir).unwrap();

    let same = Config::write_account(&root, &account).unwrap();
    let other = Config::write_account(&root, &identity()).unwrap();

    assert_eq!(same, AccountWrite::Same);
    assert_eq!(other, AccountWrite::Other);
    assert_eq!(std::fs::read_to_string(&file).unwrap(), existing);
    std::fs::remove_dir_all(&dir).unwrap();
}

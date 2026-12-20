//! `[sync] account` in `nexus-flow.toml` (NXS-575): the identity of the person's account, 64
//! lowercase hex digits, which the owner commits so that an agent session seals its pairing
//! request to that account only, never to one the sign-in names. A value that is not 64 lowercase
//! hex digits is refused, never guessed at.

use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::path::Path;

use nexus_flow_store::config::{Config, Problem};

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

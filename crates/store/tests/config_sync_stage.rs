//! `[sync] stage` in `nexus-flow.toml` (RFC 0012, "Where the choice is stored"; NXS-536): the
//! manufakt.io stage a repository's members sign in to, as a stage name and never a URL. The
//! setup writes it when the file names no stage yet, and never overwrites one.

use std::fs;
use std::path::{Path, PathBuf};

use nexus_flow_store::config::{Config, Problem};
use nexus_flow_store::repo_root::RepoRoot;

const FILE: &str = "/work/repo/nexus-flow.toml";

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("nxs-config-stage-{name}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

#[test]
fn a_file_with_a_sync_stage_names_it() {
    let text = "format = 1\n\n[space]\nrepository = \"sp_r\"\n\n[sync]\nstage = \"staging\"    # optional\n";
    let config = Config::parse(text, Path::new(FILE)).expect("the stage is a key of format 1");
    assert_eq!(config.stage.as_deref(), Some("staging"));
    assert_eq!(
        Config::parse(&config.to_toml(), Path::new(FILE)),
        Ok(config)
    );
}

#[test]
fn a_file_without_a_sync_table_names_no_stage() {
    let config = Config::new("sp_r");
    assert_eq!(config.stage, None);
    assert!(!config.to_toml().contains("[sync]"), "{}", config.to_toml());
}

#[test]
fn a_key_of_sync_other_than_stage_is_refused() {
    let text = "format = 1\n\n[space]\nrepository = \"sp_r\"\n\n[sync]\nrelay = \"wss://x/\"\n";
    let err = Config::parse(text, Path::new(FILE)).unwrap_err();
    assert_eq!(
        err.problem,
        Problem::UnknownKey {
            key: "sync.relay".into()
        }
    );
}

#[test]
fn the_stage_is_appended_to_a_file_that_names_none_and_leaves_the_rest_as_it_was() {
    let dir = scratch("append");
    let file = dir.join("nexus-flow.toml");
    let existing = "# the team's own words\nformat = 1\n\n[space]\nrepository = \"sp_team\"\n\n[git]\nbase = \"develop\"\n";
    fs::write(&file, existing).unwrap();
    let root = RepoRoot::find(&dir).unwrap();

    let written = Config::write_stage(&root, "staging").expect("the stage is written");

    assert!(written);
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with(existing), "{text}");
    let config = Config::read(&root).unwrap();
    assert_eq!(config.stage.as_deref(), Some("staging"));
    assert_eq!(config.base, "develop");
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn a_stage_the_file_names_already_is_never_overwritten() {
    let dir = scratch("keep");
    let file = dir.join("nexus-flow.toml");
    let existing = "format = 1\n\n[space]\nrepository = \"sp_team\"\n\n[sync]\nstage = \"prod\"\n";
    fs::write(&file, existing).unwrap();
    let root = RepoRoot::find(&dir).unwrap();

    let written = Config::write_stage(&root, "staging").expect("nothing to write is no error");

    assert!(!written);
    assert_eq!(fs::read_to_string(&file).unwrap(), existing);
    fs::remove_dir_all(&dir).unwrap();
}

#[test]
fn the_stage_joins_the_sync_table_that_names_the_account() {
    let dir = scratch("beside-account");
    let file = dir.join("nexus-flow.toml");
    let account = "0123456789abcdef".repeat(4);
    let existing = format!(
        "format = 1\n\n[space]\nrepository = \"sp_team\"\n\n[sync]\naccount = \"{account}\"\n"
    );
    fs::write(&file, &existing).unwrap();
    let root = RepoRoot::find(&dir).unwrap();

    let written = Config::write_stage(&root, "staging").expect("the stage is written");

    assert!(written);
    let config = Config::read(&root).unwrap();
    assert_eq!(config.stage.as_deref(), Some("staging"));
    assert_eq!(config.account, Some(account));
    fs::remove_dir_all(&dir).unwrap();
}

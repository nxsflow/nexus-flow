use super::*;

const VERSION: &str = "=0.1.0-beta.1";

fn manifest(entries: &str) -> String {
    format!("[workspace]\nmembers = []\n\n[workspace.dependencies]\n{entries}\n")
}

fn sdk(entry: &str) -> String {
    manifest(&format!("nocentraldb = {entry}"))
}

#[test]
fn accepts_an_exact_version() {
    assert_eq!(check(&sdk(&format!(r#""{VERSION}""#))).unwrap(), VERSION);
    let table = sdk(&format!(
        r#"{{ version = "{VERSION}", default-features = false }}"#
    ));
    assert_eq!(check(&table).unwrap(), VERSION);
    assert_eq!(check(&sdk(r#""=1.2.3""#)).unwrap(), "=1.2.3");
}

#[test]
fn refuses_a_version_that_is_not_exact() {
    for req in [
        "0.1.0-beta.1",
        "^0.1.0-beta.1",
        "~0.1",
        "=0.1",
        "=0",
        ">=0.1.0",
        "*",
        "=0.1.0, <0.2",
        "= 0.1.0",
    ] {
        assert!(check(&sdk(&format!(r#""{req}""#))).is_err(), "{req}");
    }
}

const TAG: &str =
    r#"{ git = "https://github.com/nocentraldb/nocentraldb", tag = "v0.7.0-alpha.15" }"#;

#[test]
fn accepts_a_tag_of_nocentraldbs_repository() {
    assert_eq!(check(&sdk(TAG)).unwrap(), "v0.7.0-alpha.15");
    let all = manifest(&format!(
        "nocentraldb = {TAG}\nncdb-core = {TAG}\nncdb-relay-server = {TAG}"
    ));
    assert_eq!(check(&all).unwrap(), "v0.7.0-alpha.15");
}

#[test]
fn refuses_a_git_source_that_is_not_one_tag_of_nocentraldbs_repository() {
    for entry in [
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", rev = "950df51e800596505944bf58dbbec8fa26f05e41" }"#,
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", branch = "main" }"#,
        r#"{ git = "https://github.com/nocentraldb/nocentraldb" }"#,
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", tag = "v0.7.0-alpha.15", rev = "950df51e800596505944bf58dbbec8fa26f05e41" }"#,
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", tag = "main" }"#,
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", tag = "v0.7" }"#,
        r#"{ git = "https://github.com/elsewhere/nocentraldb", tag = "v0.7.0-alpha.15" }"#,
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", tag = "v0.7.0-alpha.15", version = "=0.7.0" }"#,
    ] {
        assert!(check(&sdk(entry)).is_err(), "{entry}");
    }
}

#[test]
fn refuses_ncdb_crates_from_another_source_or_tag_than_the_sdk() {
    let other_tag =
        r#"{ git = "https://github.com/nocentraldb/nocentraldb", tag = "v0.7.0-alpha.14" }"#;
    let mixed = manifest(&format!("nocentraldb = {TAG}\nncdb-core = {other_tag}"));
    assert!(check(&mixed).is_err());
    let crates_io = manifest(&format!("nocentraldb = {TAG}\nncdb-core = \"{VERSION}\""));
    assert!(check(&crates_io).is_err());
}

#[test]
fn refuses_path_and_another_registry() {
    for entry in [
        r#"{ version = "=0.1.0-beta.1", path = "../nocentraldb/crates/nocentraldb" }"#,
        r#"{ version = "=0.1.0-beta.1", registry = "elsewhere" }"#,
        r#"{ path = "../nocentraldb/crates/nocentraldb" }"#,
    ] {
        assert!(check(&sdk(entry)).is_err(), "{entry}");
    }
}

#[test]
fn checks_every_ncdb_crate_the_workspace_names() {
    let pinned = format!(r#"nocentraldb = "{VERSION}""#);
    let ok = manifest(&format!(
        "{pinned}\nncdb-core = \"{VERSION}\"\nncdb-plugin = \"{VERSION}\""
    ));
    assert!(check(&ok).is_ok());
    let loose = manifest(&format!("{pinned}\nncdb-core = \"0.1.0-beta.1\""));
    assert!(check(&loose).is_err());
}

#[test]
fn refuses_a_manifest_without_the_sdk() {
    assert!(check("[workspace]\nmembers = []\n").is_err());
    assert!(check(&manifest(r#"ncdb-core = "=0.1.0-beta.1""#)).is_err());
}

#[test]
fn the_workspace_pins_the_sdk_at_an_exact_version() {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../Cargo.toml");
    let text = std::fs::read_to_string(&path).unwrap();
    check(&text).unwrap();
}

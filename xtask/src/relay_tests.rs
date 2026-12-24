use super::*;

fn lock(relays: &[&str]) -> String {
    let mut text = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"0.700.0\"\n".to_owned();
    for v in relays {
        text.push_str(&format!(
            "\n[[package]]\nname = \"ncdb-relay\"\nversion = \"{v}\"\nsource = \
             \"registry+https://github.com/rust-lang/crates.io-index\"\n"
        ));
    }
    text
}

#[test]
fn the_relay_is_the_locked_ncdb_relay_and_the_protocol_it_speaks() {
    assert_eq!(
        from_lock(&lock(&["0.5.0-beta.2"])).unwrap(),
        Relay {
            ncdb_relay: "0.5.0-beta.2".into(),
            protocol: 1,
        }
    );
}

#[test]
fn a_lock_without_exactly_one_ncdb_relay_is_refused() {
    let none = from_lock(&lock(&[])).unwrap_err().to_string();
    assert!(none.contains("no ncdb-relay"), "{none}");
    let two = from_lock(&lock(&["0.4.0-beta.2", "0.5.0-beta.2"]))
        .unwrap_err()
        .to_string();
    assert!(
        two.contains("0.4.0-beta.2") && two.contains("0.5.0-beta.2"),
        "{two}"
    );
    assert!(from_lock("not toml [").is_err());
}

#[test]
fn an_ncdb_relay_whose_protocol_nobody_checked_is_refused() {
    let err = format!("{:#}", from_lock(&lock(&["0.6.0"])).unwrap_err());
    assert!(err.contains("0.6.0") && err.contains("PROTOCOLS"), "{err}");
}

/// The protocol of the ncdb-relay the workspace pins was checked by hand: `ncdb_relay::wire::VERSIONS`
/// on the relay's side, `sync::wire::VERSIONS` in nocentraldb on the member's side (crate-private
/// there). When the pin moves, this fails until someone checks both again and adds a row to
/// [`PROTOCOLS`].
#[test]
fn the_pinned_ncdb_relay_has_a_checked_protocol() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = std::fs::read_to_string(root.join("Cargo.lock")).unwrap();
    let relay = from_lock(&text).unwrap();
    assert_eq!(relay.protocol, 1, "{relay:?}");
}

/// A git pin's crate version is the same for every alpha of a line (`0.7.0`), so its release tag
/// names it, and each alpha needs its own row.
#[test]
fn an_ncdb_relay_pinned_at_a_tag_is_named_by_the_tag() {
    let lock = "version = 4\n\n[[package]]\nname = \"ncdb-relay\"\nversion = \"0.7.0\"\nsource = \
                \"git+https://github.com/nocentraldb/nocentraldb?tag=v0.7.0-alpha.16#8810ff4b\"\n";
    assert_eq!(
        from_lock(lock).unwrap(),
        Relay {
            ncdb_relay: "0.7.0-alpha.16".into(),
            protocol: 1,
        }
    );
    let unchecked = lock.replace("alpha.16", "alpha.17");
    let err = format!("{:#}", from_lock(&unchecked).unwrap_err());
    assert!(
        err.contains("0.7.0-alpha.17") && err.contains("PROTOCOLS"),
        "{err}"
    );
}

#[test]
fn the_ncdb_relay_of_0_700_0_beta_1_speaks_protocol_1() {
    let relay = from_lock(&lock(&["0.5.0-beta.1"])).unwrap();
    assert_eq!(relay.protocol, 1);
}

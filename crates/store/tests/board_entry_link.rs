//! NXS-651: an entry's link (RFC 0014, "The entry's link"): the browser interface of the relay the
//! reader syncs through, then `/coordination/<spaceId>?entry=<key>`, the key percent-encoded; for
//! manufakt.io's relay `https://app.<stage>.manufakt.io/…`, and `None` for a relay without one.

use nexus_flow_store::board::entry_link;

const SPACE: &str = "0123456789abcdef0123456789abcdef";

#[test]
fn manufaktio_relays_link_to_their_app() {
    assert_eq!(
        entry_link(Some("wss://sync.manufakt.io/"), SPACE, "ka.12").as_deref(),
        Some("https://app.manufakt.io/coordination/0123456789abcdef0123456789abcdef?entry=ka.12")
    );
    assert_eq!(
        entry_link(Some("wss://sync.staging.manufakt.io"), SPACE, "ka.12").as_deref(),
        Some(
            "https://app.staging.manufakt.io/coordination/0123456789abcdef0123456789abcdef?entry=ka.12"
        )
    );
}

#[test]
fn the_key_is_percent_encoded() {
    assert_eq!(
        entry_link(Some("wss://sync.manufakt.io/"), SPACE, "k a&b").as_deref(),
        Some(
            "https://app.manufakt.io/coordination/0123456789abcdef0123456789abcdef?entry=k%20a%26b"
        )
    );
}

#[test]
fn another_relay_or_none_has_no_link() {
    assert_eq!(
        entry_link(Some("wss://relay.example.com/"), SPACE, "ka.12"),
        None
    );
    assert_eq!(
        entry_link(Some("ws://127.0.0.1:4000/"), SPACE, "ka.12"),
        None
    );
    assert_eq!(
        entry_link(Some("wss://sync.evilmanufakt.io/"), SPACE, "ka.12"),
        None
    );
    assert_eq!(entry_link(None, SPACE, "ka.12"), None);
}

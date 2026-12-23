//! `signSessionAccount(key, { identity, member, code })` (NXS-607; RFC 0012, "The account, signed
//! for the session"), tested natively: `sig` is HMAC-SHA256 under the 32 bytes of the link's `key`
//! over "nexus-flow-session-v1", a line feed and `identity=<identity>&member=<member>&code=<code>`,
//! an absent code written empty; `id` is the first 16 bytes of HMAC-SHA256 under `key` over
//! "nexus-flow-session-id-v1"; both base64url without padding. The expected values were computed
//! apart from the package, with Python's `hmac`. A key that is not 32 bytes of base64url is
//! refused with `invalid`, and the refusal never carries the key.

use nexus_flow_browser::sign_session_account;

/// A made-up key: the bytes 0 to 31.
const KEY: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";

/// A made-up account identity and member id.
fn identity() -> String {
    "ab".repeat(32)
}

fn member() -> String {
    "cd".repeat(32)
}

#[test]
fn the_identity_is_signed_with_the_code_as_the_contract_has_it() {
    let signed = sign_session_account(KEY, &identity(), &member(), Some("WDJB-MJHT")).unwrap();

    assert_eq!(signed.sig, "WNQ2pTsiLwb46MGZlge2fvo2OfjaF4PCHAsSs4xCzsI");
    assert_eq!(signed.id, "6tm4oZJUZtouIeF1wTxFlQ");
}

#[test]
fn an_absent_code_is_signed_empty() {
    let signed = sign_session_account(KEY, &identity(), &member(), None).unwrap();

    assert_eq!(signed.sig, "FakqkwnERffBmLA16TLyisAwtx-3R-EqgIeOZ1ACMZM");
    assert_eq!(signed.id, "6tm4oZJUZtouIeF1wTxFlQ");
}

#[test]
fn the_id_depends_on_the_key_alone() {
    let one = sign_session_account(KEY, &identity(), &member(), None).unwrap();
    let other = sign_session_account(KEY, &member(), &identity(), Some("X")).unwrap();

    assert_eq!(one.id, other.id);
    assert_ne!(one.sig, other.sig);
}

#[test]
fn a_key_that_is_not_32_bytes_of_base64url_is_refused() {
    for key in [
        "",
        "not base64!",
        "AAECAw",
        "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8=",
    ] {
        let refused = sign_session_account(key, &identity(), &member(), None).unwrap_err();
        assert_eq!(refused.kind, "invalid", "{key}");
        assert!(key.is_empty() || !refused.message.contains(key), "{key}");
    }
}

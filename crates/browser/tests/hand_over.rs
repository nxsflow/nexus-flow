//! What `engine.handOver({ port, state, mac })` sends the loopback (NXS-564; RFC 0012, "The
//! browser joins", "The signed messages"), tested natively: the body of `POST
//! http://127.0.0.1:<port>/pair` is `v=1&dir=to-nxs&state=<state>&invitation=<invitation>&sig=<hmac>`,
//! each value percent-encoded before it is signed, `sig` the HMAC-SHA256 under the 32 bytes `mac`
//! gives of "nexus-flow-connect-v1\n" and the text before `&sig=`, base64url without padding. A
//! `mac` that is not 32 bytes of base64url is refused before anything is sent, and a request the
//! browser blocked rejects with a kind of its own, `loopback-blocked`.

use nexus_flow_browser::{hand_over_message, loopback_blocked, loopback_url};

/// A made-up key: the bytes 0 to 31.
const MAC: &str = "AAECAwQFBgcICQoLDA0ODxAREhMUFRYXGBkaGxwdHh8";
const STATE: &str = "c3RhdGUtb2YtdGhlLXJ1bg";

#[test]
fn the_hand_over_is_the_browser_s_invitation_signed_as_the_contract_has_it() {
    let message = hand_over_message(STATE, "ncdb-invite:made+up/value=", MAC).unwrap();

    assert_eq!(
        message,
        "v=1&dir=to-nxs&state=c3RhdGUtb2YtdGhlLXJ1bg&invitation=ncdb-invite%3Amade%2Bup%2Fvalue%3D\
         &sig=x3cL5dP3Crz_l8BnMoX3fJbJezC0Gsbo-T6Aigl-uUY"
    );
}

#[test]
fn a_mac_that_is_no_key_is_refused_before_anything_is_sent() {
    for mac in ["", "not base64!", "AAECAw"] {
        let refused = hand_over_message(STATE, "ncdb-invite:x", mac).unwrap_err();
        assert_eq!(refused.kind, "invalid", "{mac}");
        assert!(!refused.message.contains(mac) || mac.is_empty(), "{mac}");
    }
}

#[test]
fn the_hand_over_goes_to_the_loopback_s_ip_literal() {
    assert_eq!(loopback_url(49152), "http://127.0.0.1:49152/pair");
}

#[test]
fn a_blocked_request_rejects_with_loopback_blocked() {
    let blocked = loopback_blocked("the browser blocked the request");
    assert_eq!(blocked.kind, "loopback-blocked");
    assert_eq!(blocked.message, "the browser blocked the request");
}

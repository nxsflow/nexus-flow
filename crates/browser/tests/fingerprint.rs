//! What `fingerprintWordsMatch([{ position, word }])` takes (NXS-540), tested natively: a list of
//! objects, each with a whole-number `position` and a string `word`. Anything else rejects with
//! `invalid` before the database sees it; how many words and which positions the database checks
//! itself. Every word here is made up for the test. The fingerprint of a scanned invitation
//! (NXS-685) is NoCentralDB's, compared with what the showing database gives.

use nexus_flow_browser::{invitation_fingerprint, typed_words};
use nexus_flow_facade::Engine;
use serde_json::json;

#[test]
fn a_list_of_positions_and_words_is_taken_in_its_order() {
    let typed = typed_words(&json!([
        { "position": 7, "word": "alpha" },
        { "position": 2, "word": " Beta " },
        { "position": 30, "word": "gamma" },
    ]))
    .unwrap();

    assert_eq!(
        typed,
        vec![
            (7, "alpha".to_owned()),
            (2, " Beta ".to_owned()),
            (30, "gamma".to_owned()),
        ]
    );
}

#[test]
fn anything_but_such_a_list_is_invalid() {
    for value in [
        json!(null),
        json!("alpha beta gamma"),
        json!({ "position": 1, "word": "alpha" }),
        json!([{ "position": "1", "word": "alpha" }]),
        json!([{ "position": 1.5, "word": "alpha" }]),
        json!([{ "position": -1, "word": "alpha" }]),
        json!([{ "position": 1 }]),
        json!([{ "position": 1, "word": 4 }]),
    ] {
        let refused = typed_words(&value).unwrap_err();
        assert_eq!(refused.kind, "invalid", "{value}");
    }
}

/// NXS-685: the fingerprint of a scanned invitation, for the person to compare on both screens. It
/// is NoCentralDB's: the same text `engine.invitation()` gives on the device that shows the
/// invitation, and the same 32 words, which that device now gives beside it. It needs no
/// database; a text that is no invitation rejects with `invalid`.
#[test]
fn a_scanned_invitation_has_the_fingerprint_and_words_the_showing_device_gives() {
    async fn nowhere() -> Result<String, nexus_flow_facade::RelayError> {
        Ok("ws://127.0.0.1:9".to_owned())
    }
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_time()
        .build()
        .unwrap();
    let showing = runtime
        .block_on(Engine::open_for_pairing_in_memory(nowhere))
        .unwrap();
    let shown = runtime.block_on(showing.invitation());
    assert_eq!(shown.words.len(), 32);

    let scanned = invitation_fingerprint(&shown.invitation).unwrap();
    assert_eq!(scanned.fingerprint, shown.fingerprint);
    assert_eq!(scanned.words, shown.words);
    let padded = invitation_fingerprint(&format!("  {}\n", shown.invitation)).unwrap();
    assert_eq!(
        padded, scanned,
        "the spaces around a scanned text do not matter"
    );
    assert_eq!(
        serde_json::to_value(&scanned).unwrap(),
        json!({ "fingerprint": shown.fingerprint, "words": shown.words })
    );

    for text in ["", "no invitation", &shown.fingerprint] {
        let refused = invitation_fingerprint(text).unwrap_err();
        assert_eq!(refused.kind, "invalid", "{text}");
    }
}

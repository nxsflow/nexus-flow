//! What `fingerprintWordsMatch([{ position, word }])` takes (NXS-540), tested natively: a list of
//! objects, each with a whole-number `position` and a string `word`. Anything else rejects with
//! `invalid` before the database sees it; how many words and which positions the database checks
//! itself. Every word here is made up for the test.

use nexus_flow_browser::typed_words;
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

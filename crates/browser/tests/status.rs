//! What `sync`'s `onStatus` callback gets after each turn the space is not caught up yet
//! (NXS-509), tested natively: `{ spaceId, connection, error, held, initialSyncComplete, behind,
//! unconfirmed, lastError, errorTurns }`, read from the `Behind` the seam's wait reports, so a
//! page sees why a sync waits instead of only that it waits.

use nexus_flow_browser::Turns;
use nexus_flow_facade::{Behind, SpaceBehind, SpaceId};
use serde_json::json;

const SPACE: &str = "00112233445566778899aabbccddeeff";

fn behind(connection: &'static str, error: Option<&str>, held: bool, behind: u64) -> Behind {
    let space: SpaceId = SPACE.parse().unwrap();
    Behind {
        connection,
        error: error.map(str::to_owned),
        unconfirmed: 2,
        spaces: vec![SpaceBehind {
            space,
            held,
            initial_sync_complete: held,
            behind,
        }],
    }
}

#[test]
fn a_turn_reports_what_the_sync_waits_on() {
    let mut turns = Turns::default();
    let status = turns.turn(&behind("connecting", None, false, 0));
    assert_eq!(
        serde_json::to_value(status).unwrap(),
        json!({
            "spaceId": SPACE,
            "connection": "connecting",
            "error": null,
            "held": false,
            "initialSyncComplete": false,
            "behind": 0,
            "unconfirmed": 2,
            "lastError": null,
            "errorTurns": 0
        })
    );
    let status = turns.turn(&behind("connected", None, true, 3));
    assert_eq!(
        serde_json::to_value(status).unwrap(),
        json!({
            "spaceId": SPACE,
            "connection": "connected",
            "error": null,
            "held": true,
            "initialSyncComplete": true,
            "behind": 3,
            "unconfirmed": 2,
            "lastError": null,
            "errorTurns": 0
        })
    );
}

#[test]
fn an_error_that_keeps_coming_back_is_counted_across_turns() {
    let mut turns = Turns::default();
    let first = turns.turn(&behind("offline", Some("pull_failed"), false, 0));
    assert_eq!(first.error.as_deref(), Some("pull_failed"));
    assert_eq!(first.last_error.as_deref(), Some("pull_failed"));
    assert_eq!(first.error_turns, 1);

    let between = turns.turn(&behind("connecting", None, false, 0));
    assert_eq!(
        between.error, None,
        "this turn's error, as the SDK reports it now"
    );
    assert_eq!(
        between.last_error.as_deref(),
        Some("pull_failed"),
        "the last error stays visible while the SDK reconnects"
    );
    assert_eq!(between.error_turns, 1);

    let again = turns.turn(&behind("offline", Some("pull_failed"), false, 0));
    assert_eq!(again.error_turns, 2, "the same error came back");

    let other = turns.turn(&behind("offline", Some("decrypt_failed"), false, 0));
    assert_eq!(other.last_error.as_deref(), Some("decrypt_failed"));
    assert_eq!(other.error_turns, 1, "another error starts its own count");
}

#[test]
fn a_report_without_the_space_is_not_held() {
    let mut turns = Turns::default();
    let status = turns.turn(&Behind {
        connection: "none",
        error: None,
        unconfirmed: 0,
        spaces: Vec::new(),
    });
    let shown = serde_json::to_value(status).unwrap();
    assert_eq!(shown["spaceId"], json!(null));
    assert_eq!(shown["held"], json!(false));
    assert_eq!(shown["initialSyncComplete"], json!(false));
    assert_eq!(shown["behind"], json!(0));
}

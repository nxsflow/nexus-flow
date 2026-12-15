//! What `engine.spaces()` answers (NXS-522), tested natively: `[{ spaceId, relayUrl }]`, one
//! entry per space the engine holds, in the order the seam listed them. `relayUrl` is the relay
//! the engine syncs through, as the page named it to `sync`, without the token `relayToken`
//! gives; `null` while the engine has not synced.

use nexus_flow_browser::spaces;
use nexus_flow_facade::SpaceId;
use serde_json::json;

fn space(id: &str) -> SpaceId {
    id.parse().unwrap()
}

#[test]
fn each_space_is_listed_with_the_relay_the_engine_syncs_through() {
    let held = vec![
        space("00112233445566778899aabbccddeeff"),
        space("ffeeddccbbaa99887766554433221100"),
    ];
    let listed = spaces(&held, Some("wss://relay.example/sync"));
    assert_eq!(
        serde_json::to_value(listed).unwrap(),
        json!([
            {"spaceId": "00112233445566778899aabbccddeeff", "relayUrl": "wss://relay.example/sync"},
            {"spaceId": "ffeeddccbbaa99887766554433221100", "relayUrl": "wss://relay.example/sync"},
        ])
    );
}

#[test]
fn the_relay_is_null_before_a_sync_named_one() {
    let listed = spaces(&[space("00112233445566778899aabbccddeeff")], None);
    assert_eq!(
        serde_json::to_value(listed).unwrap(),
        json!([{"spaceId": "00112233445566778899aabbccddeeff", "relayUrl": null}])
    );
}

#[test]
fn an_engine_that_holds_no_space_lists_none() {
    assert_eq!(
        serde_json::to_value(spaces(&[], Some("wss://relay.example/sync"))).unwrap(),
        json!([])
    );
}

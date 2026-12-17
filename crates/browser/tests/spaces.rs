//! What `engine.spaces()` answers (NXS-522, NXS-551), tested natively: `[{ spaceId, relayUrl,
//! kind, name }]`, one entry per space the engine holds, in the order the seam listed them.
//! `relayUrl` is the relay the engine syncs every space through, as the page named it to `sync`,
//! without the token `relayToken` gives; `null` while the engine has not synced. `kind` is
//! `repository`, `coordination` or `ad-hoc`, or `null` for a space whose kind is not known, and
//! `name` a repository space's name, as a coordination space the database holds records it.

use nexus_flow_browser::spaces;
use nexus_flow_facade::{ListedSpace, SpaceId, SpaceKind};
use serde_json::json;

fn space(id: &str) -> SpaceId {
    id.parse().unwrap()
}

fn listed(id: &str, kind: Option<SpaceKind>, name: Option<&str>) -> ListedSpace {
    ListedSpace {
        space: space(id),
        kind,
        name: name.map(str::to_owned),
    }
}

#[test]
fn each_space_is_listed_with_its_kind_its_name_and_the_relay_the_engine_syncs_through() {
    let held = vec![
        listed(
            "00112233445566778899aabbccddeeff",
            Some(SpaceKind::Repository),
            Some("nexus-flow"),
        ),
        listed(
            "ffeeddccbbaa99887766554433221100",
            Some(SpaceKind::Coordination),
            None,
        ),
    ];
    let listed = spaces(&held, Some("wss://relay.example/sync"));
    assert_eq!(
        serde_json::to_value(listed).unwrap(),
        json!([
            {
                "spaceId": "00112233445566778899aabbccddeeff",
                "relayUrl": "wss://relay.example/sync",
                "kind": "repository",
                "name": "nexus-flow",
            },
            {
                "spaceId": "ffeeddccbbaa99887766554433221100",
                "relayUrl": "wss://relay.example/sync",
                "kind": "coordination",
                "name": null,
            },
        ])
    );
}

#[test]
fn a_space_of_no_known_kind_and_no_name_lists_both_as_null() {
    let held = [listed("00112233445566778899aabbccddeeff", None, None)];
    assert_eq!(
        serde_json::to_value(spaces(&held, None)).unwrap(),
        json!([{
            "spaceId": "00112233445566778899aabbccddeeff",
            "relayUrl": null,
            "kind": null,
            "name": null,
        }])
    );
}

#[test]
fn an_ad_hoc_space_is_listed_as_ad_hoc() {
    let held = [listed(
        "00112233445566778899aabbccddeeff",
        Some(SpaceKind::AdHoc),
        None,
    )];
    let value = serde_json::to_value(spaces(&held, None)).unwrap();
    assert_eq!(value[0]["kind"], "ad-hoc");
}

#[test]
fn an_engine_that_holds_no_space_lists_none() {
    assert_eq!(
        serde_json::to_value(spaces(&[], Some("wss://relay.example/sync"))).unwrap(),
        json!([])
    );
}

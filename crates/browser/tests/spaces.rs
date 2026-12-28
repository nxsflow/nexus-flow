//! What `engine.spaces()` answers (NXS-522, NXS-551), tested natively: `[{ spaceId, relayUrl,
//! kind, name }]`, one entry per space the engine holds, in the order the seam listed them.
//! `relayUrl` is the relay the engine syncs every space through, as the page named it to `sync`,
//! without the token `relayToken` gives; `null` while the engine has not synced. `kind` is
//! `repository`, `coordination` or `ad-hoc`, or `null` for a space whose kind is not known, and
//! `name` a repository space's name, as a coordination space the database holds records it.
//! `host`, `org` and `repo` are a repository space's origin (NXS-553; RFC 0012, "The repository's
//! origin in the space"), all three `null` for a space without one, never empty strings.
//! `isDefault` marks the account's default coordination space (NXS-651; RFC 0014, "The browser
//! package"), and no other space.

use nexus_flow_browser::spaces;
use nexus_flow_facade::{ListedSpace, RepositoryOrigin, SpaceId, SpaceKind};
use serde_json::json;

fn space(id: &str) -> SpaceId {
    id.parse().unwrap()
}

fn listed(id: &str, kind: Option<SpaceKind>, name: Option<&str>) -> ListedSpace {
    ListedSpace {
        space: space(id),
        kind,
        name: name.map(str::to_owned),
        origin: None,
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
    let listed = spaces(&held, Some("wss://relay.example/sync"), None);
    assert_eq!(
        serde_json::to_value(listed).unwrap(),
        json!([
            {
                "spaceId": "00112233445566778899aabbccddeeff",
                "relayUrl": "wss://relay.example/sync",
                "kind": "repository",
                "isDefault": false,
                "name": "nexus-flow",
                "host": null,
                "org": null,
                "repo": null,
            },
            {
                "spaceId": "ffeeddccbbaa99887766554433221100",
                "relayUrl": "wss://relay.example/sync",
                "kind": "coordination",
                "isDefault": false,
                "name": null,
                "host": null,
                "org": null,
                "repo": null,
            },
        ])
    );
}

#[test]
fn a_space_of_no_known_kind_and_no_name_lists_both_as_null() {
    let held = [listed("00112233445566778899aabbccddeeff", None, None)];
    assert_eq!(
        serde_json::to_value(spaces(&held, None, None)).unwrap(),
        json!([{
            "spaceId": "00112233445566778899aabbccddeeff",
            "relayUrl": null,
            "kind": null,
            "isDefault": false,
            "name": null,
            "host": null,
            "org": null,
            "repo": null,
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
    let value = serde_json::to_value(spaces(&held, None, None)).unwrap();
    assert_eq!(value[0]["kind"], "ad-hoc");
}

#[test]
fn an_engine_that_holds_no_space_lists_none() {
    assert_eq!(
        serde_json::to_value(spaces(&[], Some("wss://relay.example/sync"), None)).unwrap(),
        json!([])
    );
}

#[test]
fn a_repository_space_with_an_origin_lists_its_host_org_and_repo() {
    let mut space = listed(
        "00112233445566778899aabbccddeeff",
        Some(SpaceKind::Repository),
        None,
    );
    space.origin = Some(RepositoryOrigin {
        host: "gitlab.com".to_owned(),
        org: "Group/Sub".to_owned(),
        repo: "Project".to_owned(),
    });
    let value = serde_json::to_value(spaces(&[space], None, None)).unwrap();
    assert_eq!(value[0]["host"], "gitlab.com");
    assert_eq!(value[0]["org"], "Group/Sub");
    assert_eq!(value[0]["repo"], "Project");
}

#[test]
fn the_account_s_default_coordination_space_is_marked_is_default() {
    let held = vec![
        listed(
            "00112233445566778899aabbccddeeff",
            Some(SpaceKind::Coordination),
            None,
        ),
        listed(
            "ffeeddccbbaa99887766554433221100",
            Some(SpaceKind::Coordination),
            None,
        ),
        listed(
            "0123456789abcdef0123456789abcdef",
            Some(SpaceKind::Repository),
            Some("app"),
        ),
    ];
    let value = serde_json::to_value(spaces(
        &held,
        None,
        Some(space("ffeeddccbbaa99887766554433221100")),
    ))
    .unwrap();
    let marked: Vec<&serde_json::Value> = value
        .as_array()
        .unwrap()
        .iter()
        .map(|s| &s["isDefault"])
        .collect();
    assert_eq!(marked, [&json!(false), &json!(true), &json!(false)]);
    let text = serde_json::to_string(&value[1]).unwrap();
    assert!(
        text.find("\"kind\"").unwrap() < text.find("\"isDefault\"").unwrap()
            && text.find("\"isDefault\"").unwrap() < text.find("\"name\"").unwrap(),
        "isDefault follows kind: {text}"
    );
}

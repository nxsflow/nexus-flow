//! The screen of `nxs sync` (NXS-333, card B8): a first line like a traffic light, the member's
//! fields aligned, then each space whose changes the relay refused, with what to do.

use super::{AdmissionOutput, NotAdded, Refused, Status};
use crate::output::{Render, Style};

/// 2026-12-05T12:00:00Z.
const NOW: i64 = 1_796_472_000;

fn style(color: bool, verbose: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose,
        now: NOW,
    }
}

const MEMBER: &str = "a91f00000000000000000000000000000000000000000000000000000000ff02";
const SPACE: &str = "9c1e0000000000000000000000000077";

fn status(unconfirmed: u64, refused: Vec<Refused>) -> Status {
    Status {
        member: Some(MEMBER.to_owned()),
        relay: Some("https://relay.example.dev".to_owned()),
        sign_in: None,
        signed_in_until: None,
        admission: None,
        unconfirmed,
        synced_at: Some("2026-12-05T11:57:00Z".to_owned()),
        refused,
        not_added: Vec::new(),
        coordination_file_stale: None,
        genesis: None,
        warning: None,
        setup: None,
    }
}

fn not_a_member(changes: u64) -> Refused {
    Refused {
        space: SPACE.to_owned(),
        code: "not_a_member".to_owned(),
        changes,
        reason: None,
    }
}

#[test]
fn refused_changes_turn_the_light_red_and_say_what_to_do() {
    let screen = status(2, vec![not_a_member(2)]).pretty(&style(false, false));

    assert_eq!(
        screen,
        "✗ 2 changes refused by the relay\n\
         \n  member       a91f…02\
         \n  relay        https://relay.example.dev\
         \n  last sync    3 min ago\
         \n  unconfirmed  2\n\
         \n  refused  space 9c1e…  2 changes, first with not_a_member\
         \n           they stay on this device; ask pm to add this member\n"
    );
}

#[test]
fn nothing_unconfirmed_is_in_sync_in_green() {
    let screen = status(0, Vec::new()).pretty(&style(true, false));

    assert_eq!(screen.lines().next(), Some("\x1b[32m✓ in sync\x1b[0m"));
}

#[test]
fn unconfirmed_changes_are_yellow_and_one_is_singular() {
    let many = status(3, Vec::new()).pretty(&style(true, false));
    let one = status(1, Vec::new()).pretty(&style(false, false));

    assert_eq!(
        many.lines().next(),
        Some("\x1b[33m○ 3 changes not confirmed yet\x1b[0m")
    );
    assert_eq!(one.lines().next(), Some("○ 1 change not confirmed yet"));
}

#[test]
fn refused_is_red_with_colour() {
    let screen = status(1, vec![not_a_member(1)]).pretty(&style(true, false));

    assert_eq!(
        screen.lines().next(),
        Some("\x1b[31m✗ 1 change refused by the relay\x1b[0m")
    );
}

#[test]
fn without_a_relay_it_is_an_island_dimmed() {
    let island = Status {
        member: None,
        relay: None,
        sign_in: None,
        signed_in_until: None,
        admission: None,
        unconfirmed: 0,
        synced_at: None,
        refused: Vec::new(),
        not_added: Vec::new(),
        coordination_file_stale: None,
        genesis: None,
        warning: None,
        setup: None,
    };

    let screen = island.pretty(&style(false, false));
    let coloured = island.pretty(&style(true, false));

    assert_eq!(
        screen,
        "island — no relay set\n\
         \n  member       none yet\
         \n  relay        none\
         \n  last sync    never\
         \n  unconfirmed  0\n"
    );
    assert_eq!(
        coloured.lines().next(),
        Some("\x1b[2misland — no relay set\x1b[0m")
    );
}

#[test]
fn verbose_shows_the_member_and_the_space_in_full() {
    let screen = status(2, vec![not_a_member(2)]).pretty(&style(false, true));

    assert!(
        screen.contains(&format!("  member       {MEMBER}\n")),
        "{screen}"
    );
    assert!(
        screen.contains(&format!("  refused  space {SPACE}  2 changes")),
        "{screen}"
    );
}

#[test]
fn the_markdown_says_one_refused_change_in_the_singular() {
    let one = status(1, vec![not_a_member(1)]).markdown();
    let two = status(2, vec![not_a_member(2)]).markdown();

    assert!(
        one.contains(&format!(
            "- space `{SPACE}`: the relay refused 1 change, first with `not_a_member`; it stays on this device\n"
        )),
        "{one}"
    );
    assert!(
        two.contains(&format!(
            "- space `{SPACE}`: the relay refused 2 changes, first with `not_a_member`; they stay on this device\n"
        )),
        "{two}"
    );
}

fn admission_failed() -> Refused {
    Refused {
        space: SPACE.to_owned(),
        code: "admission_failed".to_owned(),
        changes: 1,
        reason: Some("no admission could be had for the new space"),
    }
}

#[test]
fn the_markdown_says_why_a_new_space_was_not_admitted() {
    let text = status(5, vec![admission_failed()]).markdown();

    assert!(
        text.contains(&format!(
            "- space `{SPACE}`: the relay refused 1 change, first with `admission_failed` (no admission could be had for the new space); it stays on this device\n"
        )),
        "{text}"
    );
}

#[test]
fn the_screen_says_why_a_new_space_was_not_admitted_and_that_the_next_sync_asks_again() {
    let screen = status(5, vec![admission_failed()]).pretty(&style(false, false));

    assert!(
        screen.contains(
            "1 change, first with admission_failed: no admission could be had for the new space\n"
        ),
        "{screen}"
    );
    assert!(
        screen.contains("they stay on this device; the next nxs sync asks for an admission again"),
        "{screen}"
    );
}

#[test]
fn the_screen_and_the_markdown_say_how_the_last_admission_call_ended() {
    let mut refused = status(5, vec![admission_failed()]);
    refused.admission = Some(AdmissionOutput {
        outcome: "refused",
        status: Some(503),
        error: Some("Unavailable".to_owned()),
    });

    let screen = refused.pretty(&style(false, false));
    let text = refused.markdown();

    assert!(
        screen.contains("  admission  manufakt.io's relayApi.admission answered 503 Unavailable\n"),
        "{screen}"
    );
    assert!(
        text.contains("- manufakt.io's relayApi.admission last answered 503 Unavailable\n"),
        "{text}"
    );
}

fn not_added_coordination() -> Status {
    let mut synced = status(0, Vec::new());
    synced.not_added = vec![NotAdded::new(SPACE.to_owned(), "coordination")];
    synced
}

const HINT: &str = "this member is not in the coordination space, so nxs did not wait for it: a person's device that is an admin there adds it with `nxs member add <invitation> --role <role>`, pm with the invitation `nxs session invitation` prints";

#[test]
fn the_json_names_a_space_the_member_is_not_in_with_its_code_and_a_hint() {
    let json = serde_json::to_value(not_added_coordination()).unwrap();

    assert_eq!(
        json["not_added"],
        serde_json::json!([{
            "space": SPACE,
            "kind": "coordination",
            "code": "not_added",
            "hint": HINT,
        }])
    );
}

#[test]
fn the_screen_and_the_markdown_name_a_space_the_member_is_not_in() {
    let screen = not_added_coordination().pretty(&style(false, false));
    let text = not_added_coordination().markdown();

    assert_eq!(screen.lines().next(), Some("✓ in sync"));
    assert!(
        screen.ends_with(&format!(
            "\n  not added  space 9c1e…  coordination\n             {HINT}\n"
        )),
        "{screen}"
    );
    assert!(
        text.contains(&format!(
            "- space `{SPACE}` (coordination): `not_added`; {HINT}\n"
        )),
        "{text}"
    );
}

#[test]
fn a_space_the_sync_did_not_wait_for_reaches_the_output() {
    let space = SPACE.parse().unwrap();
    let synced = nexus_flow_facade::SyncStatus {
        member: Some(MEMBER.to_owned()),
        relay: None,
        sign_in: None,
        signed_in_until: None,
        admission: None,
        unconfirmed: 0,
        synced_at: None,
        refused: Vec::new(),
        genesis: None,
        not_added: vec![nexus_flow_facade::SpaceNotAdded {
            space,
            kind: "coordination",
        }],
        coordination_file_stale: None,
    };

    let json = serde_json::to_value(Status::from(synced)).unwrap();

    assert_eq!(json["not_added"][0]["space"], SPACE);
    assert_eq!(json["not_added"][0]["code"], "not_added");
}

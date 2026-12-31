//! The screen of `nxs goal add`, `status` and `edit` (NXS-333, G1): one `✓` line naming the
//! write and the goal's key, then the goal's fields aligned and its description; the ids, times
//! and who set what only with `-v`.

use super::{Record, Verb};
use crate::output::{Render, Style};

const MEMBER: &str = "a91f000000000000000000000000000000000000000000000000000000000002";

fn style(verbose: bool) -> Style {
    Style {
        color: false,
        width: 100,
        verbose,
        now: 0,
    }
}

fn record(verb: Verb) -> Record {
    Record {
        id: "00112233445566778899aabbccddeeff".to_owned(),
        key: "G-3".to_owned(),
        title: "Keys rotate by themselves".to_owned(),
        space: "repository",
        consumer: None,
        contributors: Vec::new(),
        moved_to: None,
        moved_from: None,
        description: Some("No person rotates a key by hand.\n".to_owned()),
        reached_when: Some("a key older than 90 days is rotated".to_owned()),
        target_date: None,
        status: "focus",
        position: Some(1),
        status_at: Some("2026-12-05T11:57:00Z".to_owned()),
        status_comment: None,
        status_by: Some(MEMBER.to_owned()),
        owner: Some("carsten".to_owned()),
        created_at: Some("2026-12-04T10:00:00Z".to_owned()),
        created_by: Some(MEMBER.to_owned()),
        conflict: None,
        tickets: Some(Vec::new()),
        requests: Vec::new(),
        verb,
    }
}

#[test]
fn add_is_a_tick_the_fields_and_the_description() {
    assert_eq!(
        record(Verb::Add).pretty(&style(false)),
        "✓ added goal G-3 to the repository space\n\
         \n  title         Keys rotate by themselves\
         \n  status        focus, position 1\
         \n  space         repository\
         \n  reached when  a key older than 90 days is rotated\
         \n  owner         carsten\n\
         \nNo person rotates a key by hand.\n"
    );
}

#[test]
fn status_and_edit_name_their_write() {
    let status = record(Verb::Status).pretty(&style(false));
    let edit = record(Verb::Edit).pretty(&style(false));

    assert!(
        status.starts_with("✓ set goal G-3 to focus\n\n"),
        "{status}"
    );
    assert!(edit.starts_with("✓ edited goal G-3\n\n"), "{edit}");
}

#[test]
fn verbose_adds_the_id_the_times_and_who() {
    let screen = record(Verb::Add).pretty(&style(true));

    assert!(
        screen.contains("  id            00112233445566778899aabbccddeeff\n"),
        "{screen}"
    );
    assert!(
        screen.contains("  created       2026-12-04T10:00:00Z\n"),
        "{screen}"
    );
    assert!(
        screen.contains(&format!("  created by    {MEMBER}\n")),
        "{screen}"
    );
    assert!(
        screen.contains(&format!("  status by     {MEMBER}\n")),
        "{screen}"
    );
    assert!(!record(Verb::Add).pretty(&style(false)).contains(MEMBER));
}

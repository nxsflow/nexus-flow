//! `nxs prime`'s tickets part (RFC 0003, "`nxs prime`", "The tickets"): the role file's `prime`
//! block chooses it. `tickets: next` prints `{kind: "next", limit, next}`, where `next` is what
//! `nxs ticket next --limit <limit>` prints, the limit 7 when the block gives none; `tickets: own`
//! prints `{kind: "own", ticket}`, where `ticket` is what `nxs ticket show <ticket_key>` prints, or
//! `null` when the role record names no ticket or the local copy does not hold it. In JSON the
//! key `tickets` follows the role block and precedes `decision_topics` and `decisions`; in
//! Markdown the part stands under "# Next tickets" or "# Your ticket", between "# Role" and
//! "# Decisions in force", and when `own` finds no ticket the line under the heading says why.
//!
//! Linux only, as `prime_role.rs`, whose fixture it shares.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use prime_space::{without_texts, without_usage, Space};
use serde_json::Value;

/// The text of `text` from `from` up to the first `to` after it.
fn between<'a>(text: &'a str, from: &str, to: &str) -> &'a str {
    let start = text
        .find(from)
        .unwrap_or_else(|| panic!("{from} in {text}"));
    let end = text[start..]
        .find(to)
        .unwrap_or_else(|| panic!("{to} after {from} in {text}"))
        + start;
    &text[start..end]
}

#[test]
fn tickets_next_prints_what_ticket_next_prints_with_the_limit_seven_or_the_blocks() {
    let space = Space::new("prime-tickets-next");
    let pm = space.pm.clone();
    space.role_file("pm", "---\nprime:\n  tickets: next\n---\n\n# Role: pm\n");
    let coder = space.coder(None);
    space.role_file(
        "coder",
        "---\nprime:\n  tickets: next\n  limit: 2\n  topics: [sessions]\n---\n\n# Role: coder\n",
    );

    let pm_text = space.read(Some(&pm), &["prime"]);
    let pm_md = space.read(Some(&pm), &["prime", "--md"]);
    let next7 = space.read(Some(&pm), &["ticket", "next", "--limit", "7"]);
    let next7_md = space.read(Some(&pm), &["ticket", "next", "--limit", "7", "--md"]);
    let coder_text = space.read(Some(&coder), &["prime"]);
    let next2 = space.read(Some(&coder), &["ticket", "next", "--limit", "2"]);

    assert!(next7.contains(&space.ticket_key), "{next7}");
    assert!(
        pm_text.contains(&format!(
            "\"tickets\":{{\"kind\":\"next\",\"limit\":7,\"next\":{}}},\"decisions\":",
            next7.trim_end()
        )),
        "tickets before decisions: {pm_text}"
    );
    assert!(
        pm_text.find("\"goals\":") < pm_text.find("\"tickets\":"),
        "tickets after the text parts: {pm_text}"
    );
    assert!(
        coder_text.contains(&format!(
            "\"tickets\":{{\"kind\":\"next\",\"limit\":2,\"next\":{}}},\"decision_topics\":",
            next2.trim_end()
        )),
        "the block's limit, and tickets before decision_topics: {coder_text}"
    );
    assert_eq!(
        between(
            without_usage(&pm_md),
            "# Next tickets\n",
            "# Decisions in force\n"
        ),
        format!("# Next tickets\n\n{next7_md}\n"),
        "{pm_md}"
    );
    assert!(
        without_usage(&pm_md).starts_with("# Role\n"),
        "the role block before the tickets part: {pm_md}"
    );
}

#[test]
fn tickets_own_prints_what_ticket_show_prints_for_the_records_ticket() {
    let space = Space::new("prime-tickets-own");
    let coder = space.coder(Some(&space.ticket()));
    space.role_file(
        "coder",
        "---\nprime:\n  tickets: own\n---\n\n# Role: coder\n",
    );

    let text = space.read(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);
    let show = space.read(Some(&coder), &["ticket", "show", &space.ticket_key]);
    let show_md = space.read(Some(&coder), &["ticket", "show", &space.ticket_key, "--md"]);

    assert!(
        text.contains(&format!(
            "\"tickets\":{{\"kind\":\"own\",\"ticket\":{}}},\"decisions\":",
            show.trim_end()
        )),
        "{text}"
    );
    assert_eq!(
        between(
            without_usage(&md),
            "# Your ticket\n",
            "# Decisions in force\n"
        ),
        format!("# Your ticket\n\n{show_md}\n"),
        "{md}"
    );
}

#[test]
fn tickets_own_without_a_ticket_prints_null_and_says_why() {
    let space = Space::new("prime-tickets-own-none");
    let own = "---\nprime:\n  tickets: own\n---\n\n# Role: coder\n";
    // A ticket the local copy does not hold: an object id no ticket has.
    let missing = format!("{}/00112233445566778899aabbccddeeff", space.space);
    let unsynced = space.coder(Some(&missing));
    let none = space.coder(None);
    space.role_file("coder", own);

    let none_json = space.ok(Some(&none), &["prime"]);
    let none_md = space.read(Some(&none), &["prime", "--md"]);
    let unsynced_json = space.ok(Some(&unsynced), &["prime"]);
    let unsynced_md = space.read(Some(&unsynced), &["prime", "--md"]);

    let expected: Value = serde_json::json!({ "kind": "own", "ticket": null });
    assert_eq!(none_json["tickets"], expected, "{none_json}");
    assert_eq!(unsynced_json["tickets"], expected, "{unsynced_json}");
    assert!(
        without_texts(&none_md).contains(
            "- role_source: files\n\n# Role: coder\n\n# Your ticket\n\nThe role record names no ticket.\n\n# Decisions in force\n"
        ),
        "{none_md}"
    );
    assert!(
        without_texts(&unsynced_md).contains(&format!(
            "- ticket: {missing}\n\n# Role: coder\n\n# Your ticket\n\nThe ticket is not in the local copy yet; `nxs sync` fetches it.\n\n# Decisions in force\n"
        )),
        "{unsynced_md}"
    );
}

#[test]
fn without_tickets_in_the_block_there_is_no_tickets_part() {
    let space = Space::new("prime-tickets-absent");
    let coder = space.coder(Some(&space.ticket()));
    space.role_file(
        "coder",
        "---\nprime:\n  topics: [sessions]\n---\n\n# Role: coder\n",
    );
    space.role_file("pm", "---\nprime:\n  tickets: nope\n---\n\n# Role: pm\n");

    let coder_json = space.ok(Some(&coder), &["prime"]);
    let coder_md = space.read(Some(&coder), &["prime", "--md"]);
    let pm_json = space.ok(Some(&space.pm), &["prime"]);

    assert!(coder_json.get("tickets").is_none(), "{coder_json}");
    assert!(!coder_md.contains("# Your ticket"), "{coder_md}");
    assert!(!coder_md.contains("# Next tickets"), "{coder_md}");
    assert!(
        pm_json.get("tickets").is_none(),
        "an invalid block: {pm_json}"
    );
    assert_eq!(pm_json["role_error"]["code"], "invalid_prime_block");
}

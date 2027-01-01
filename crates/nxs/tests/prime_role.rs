//! `nxs prime`'s role block (RFC 0003, "`nxs prime`"): run as a session, `nxs prime` prints the
//! session's `role`, `role_source`, `ticket` and `ticket_key` from its role record, and the
//! role's body as `role_text`, as keys before the text parts in JSON, and under "# Role" in
//! Markdown, the body after the list (RFC 0013, "`nxs prime`"). The
//! Markdown's `ticket` line shows the key, or the record's ref when the local copy does not hold
//! the ticket, and is left out when the record names no ticket. `decisions` is unchanged. Run as
//! the device, it prints no role block.
//!
//! The role file's `prime` block (NXS-344): with `topics`, `decision_topics` follows the role
//! block, sorted and without repeats and then `all`, and `decisions` holds only the decisions in
//! force with one of them or with `all`; Markdown says so in a line under "# Decisions in force".
//! An invalid block or a missing role file prints every decision in force and adds
//! `role_error` after `ticket_key`, and in Markdown as the Role list's last line, with exit
//! 0. The text parts, which `prime_factory_space.rs` tests, are left out of the comparisons.
//!
//! The device adds pm, pm adds its coder sessions with their tickets, and each syncs through the
//! in-process test relay. The sessions' commands run the `nxs` binary in a process of its own,
//! with `NXS_SESSION` and `NXS_DATA_DIR` set, as in `session_commands.rs`; this process's
//! environment is never changed. Linux only, for that reason.

#![cfg(target_os = "linux")]

mod common;
mod prime_space;

use std::fs;

use common::{nxs, stdout};
use prime_space::{decisions_part, usage_part, without_texts, without_usage, Space};
use serde_json::Value;

#[test]
fn a_coder_session_prints_its_role_block_before_the_decisions() {
    let space = Space::new("prime-role-coder");
    let coder = space.coder(Some(&space.ticket()));

    let text = space.read(Some(&coder), &["prime"]);
    let md = space.read(Some(&coder), &["prime", "--md"]);

    let device = space.device_prime();
    let expected = format!(
        "{}\"role\":\"coder\",\"role_source\":\"files\",\"role_version\":",
        usage_part(&device),
    );
    assert!(
        text.starts_with(&expected),
        "the usage first, as a device prints it, then the role block: {text}"
    );
    let json: Value = serde_json::from_str(&text).unwrap();
    assert_eq!(json["ticket"], space.ticket().as_str());
    assert_eq!(json["ticket_key"], space.ticket_key.as_str());
    assert_eq!(json["role_text"], "# Role: coder\n");
    assert_eq!(
        decisions_part(&text),
        decisions_part(&device),
        "decisions is byte for byte what it is without the role block"
    );
    assert!(
        !device.contains("\"role\""),
        "the device prints no role block: {device}"
    );
    let device_md = without_texts(&stdout(&nxs(
        &space.base,
        &space.base.join("repo"),
        &["--md", "prime"],
    )));
    let (usage_md, decisions_md) = device_md.split_at(
        device_md
            .find("# Decisions in force\n")
            .expect("a decisions part"),
    );
    assert!(usage_md.starts_with("# Using nxs\n"), "{device_md}");
    assert_eq!(
        without_texts(&md),
        format!(
            "{usage_md}# Role\n\n- role: coder\n- role_source: files\n- ticket: {}\n\n# Role: coder\n\n{decisions_md}",
            space.ticket_key
        )
    );
}

#[test]
fn the_ticket_line_falls_back_to_the_ref_and_is_left_out_without_a_ticket() {
    let space = Space::new("prime-role-fallback");
    // A ticket the local copy does not hold: an object id no ticket has.
    let missing = format!("{}/00112233445566778899aabbccddeeff", space.space);
    let coder = space.coder(Some(&missing));

    let missing_json = space.ok(Some(&coder), &["prime"]);
    let missing_md = space.read(Some(&coder), &["prime", "--md"]);
    let pm_json = space.ok(Some(&space.pm), &["prime"]);
    let pm_md = space.read(Some(&space.pm), &["prime", "--md"]);

    assert_eq!(missing_json["ticket"], missing.as_str());
    assert_eq!(missing_json["ticket_key"], Value::Null);
    assert!(
        without_texts(without_usage(&missing_md)).starts_with(&format!(
            "# Role\n\n- role: coder\n- role_source: files\n- ticket: {missing}\n\n# Role: coder\n\n# Decisions in force\n"
        )),
        "{missing_md}"
    );
    assert_eq!(pm_json["role"], "pm");
    assert_eq!(pm_json["role_source"], "files");
    assert_eq!(
        pm_json.get("ticket"),
        Some(&Value::Null),
        "present and null: {pm_json}"
    );
    assert_eq!(
        pm_json.get("ticket_key"),
        Some(&Value::Null),
        "present and null: {pm_json}"
    );
    assert!(
        without_texts(without_usage(&pm_md)).starts_with(
            "# Role\n\n- role: pm\n- role_source: files\n\n# Role: pm\n\n# Decisions in force\n"
        ),
        "{pm_md}"
    );
}

/// The titles of `decisions` in a prime's JSON.
fn titles(prime: &Value) -> Vec<&str> {
    prime["decisions"]
        .as_array()
        .expect("a decisions list")
        .iter()
        .map(|d| d["title"].as_str().unwrap())
        .collect()
}

#[test]
fn a_prime_block_with_topics_prints_decision_topics_and_only_their_decisions_and_all() {
    let space = Space::new("prime-role-topics");
    space.decision("A review rule", "review");
    space.decision("A rule for everyone", "all");
    space.decision("An unrelated rule", "other");
    space.role_file(
        "pm",
        "---\nname: pm\nprime:\n  topics: [sessions, review, sessions, all]\n---\n\n# Role: pm\n",
    );

    let text = space.read(Some(&space.pm), &["prime"]);
    let json: Value = serde_json::from_str(&text).unwrap();
    let md = space.read(Some(&space.pm), &["prime", "--md"]);
    let device: Value = serde_json::from_str(&space.device_prime()).unwrap();

    assert!(
        text.contains("\"decision_topics\":[\"review\",\"sessions\",\"all\"],\"decisions\":["),
        "decision_topics sorted, unique, then all, right before decisions: {text}"
    );
    assert!(json.get("role_error").is_none(), "{json}");
    let expected: Vec<&str> = titles(&device)
        .into_iter()
        .filter(|t| *t != "An unrelated rule")
        .collect();
    assert_eq!(expected.len(), 3, "{device}");
    assert_eq!(
        titles(&json),
        expected,
        "in the order of every decision in force"
    );
    assert!(
        without_usage(&md).contains(
            "# Decisions in force\n\nOnly the topics review, sessions and all; `nxs decision list --current` prints every decision in force.\n\n"
        ),
        "{md}"
    );
    assert!(!md.contains("An unrelated rule"), "{md}");
    assert!(
        device.get("decision_topics").is_none(),
        "the device reads no role file: {device}"
    );
}

#[test]
fn an_invalid_block_or_a_missing_role_file_prints_role_error_and_every_decision() {
    let space = Space::new("prime-role-file-error");
    space.decision("A review rule", "review");
    space.role_file("legal", "# Role: legal\n");
    let legal = space.role_session("legal", None);
    fs::remove_file(space.base.join("repo/factory/roles/legal.md")).unwrap();
    let coder = space.coder(None);
    space.role_file(
        "coder",
        "---\nprime:\n  topic: [review]\n---\n\n# Role: coder\n",
    );
    space.role_file("pm", "---\nprime: [tickets\n---\n# Role: pm\n");

    let device = space.device_prime();
    let coder_text = space.read(Some(&coder), &["prime"]);
    let coder_md = space.read(Some(&coder), &["prime", "--md"]);
    let legal_json = space.ok(Some(&legal), &["prime"]);
    let pm_json = space.ok(Some(&space.pm), &["prime"]);

    let coder_json: Value = serde_json::from_str(&coder_text).unwrap();
    let error = &coder_json["role_error"];
    assert_eq!(error["code"], "invalid_prime_block", "{coder_json}");
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains("factory/roles/coder.md") && message.contains("prime.topic"),
        "names the file and the key: {message}"
    );
    assert!(
        coder_text.contains(&format!(
            "\"ticket_key\":null,\"role_error\":{{\"code\":\"invalid_prime_block\",\"message\":{}}},\"role_text\":",
            serde_json::to_string(message).unwrap()
        )),
        "role_error follows ticket_key: {coder_text}"
    );
    assert!(
        coder_json.get("decision_topics").is_none(),
        "no decision_topics: {coder_json}"
    );
    assert_eq!(
        decisions_part(&coder_text),
        decisions_part(&device),
        "every decision in force"
    );
    // The decisions are dated the day the test runs, so the line after the heading starts with
    // that day's date, whatever the year.
    let md = without_texts(without_usage(&coder_md));
    let decisions = md
        .strip_prefix(&format!(
            "# Role\n\n- role: coder\n- role_source: files\n- role_error: {message}\n\n# Role: coder\n\n# Decisions in force\n\n"
        ))
        .unwrap_or_else(|| panic!("{coder_md}"))
        .as_bytes();
    assert!(
        decisions.len() > 10
            && decisions[..10]
                .iter()
                .enumerate()
                .all(|(at, byte)| if at == 4 || at == 7 {
                    *byte == b'-'
                } else {
                    byte.is_ascii_digit()
                }),
        "a decision line dated YYYY-MM-DD follows: {coder_md}"
    );
    assert_eq!(legal_json["role_error"]["code"], "role_missing");
    assert!(
        legal_json["role_error"]["message"]
            .as_str()
            .unwrap()
            .contains("factory/roles/legal.md"),
        "{legal_json}"
    );
    assert_eq!(pm_json["role_error"]["code"], "invalid_prime_block");
    assert_eq!(titles(&pm_json).len(), 2, "{pm_json}");
    assert!(
        !device.contains("role_error"),
        "the device reads no role file: {device}"
    );
}

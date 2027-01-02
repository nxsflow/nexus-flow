//! The screens of `nxs member` (NXS-333, card B9 and G1): `list` as a table of role, member, kind,
//! ticket and tag, sessions under their parent, the account fields only with `-v`, and a footer;
//! a write as one `✓` line and the member's fields aligned; `pair` its response in full.

use super::{Printed, Row, Verb};
use crate::output::{Render, Style};

fn style(verbose: bool) -> Style {
    Style {
        color: false,
        width: 100,
        verbose,
        now: 0,
    }
}

const OWNER: &str = "a91f000000000000000000000000000000000000000000000000000000000002";
const PM: &str = "b7c4000000000000000000000000000000000000000000000000000000000011";
const CODER: &str = "3e0d00000000000000000000000000000000000000000000000000000000009a";
const ACCOUNT: &str = "acct-fingerprint";
const IDENTITY: &str = "1d0e000000000000000000000000000000000000000000000000000000000044";

fn owner() -> Row {
    Row {
        member: OWNER.to_owned(),
        kind: "device",
        role: Some("owner".to_owned()),
        ticket: None,
        parent: None,
        tag: Some("NXS".to_owned()),
        tag_shared: false,
        account: ACCOUNT.to_owned(),
        account_identity: Some(IDENTITY.to_owned()),
        ticket_key: None,
    }
}

fn pm() -> Row {
    Row {
        member: PM.to_owned(),
        kind: "agent",
        role: Some("pm".to_owned()),
        tag: Some("P".to_owned()),
        ..owner()
    }
}

fn coder() -> Row {
    Row {
        member: CODER.to_owned(),
        kind: "subAgent",
        role: Some("coder".to_owned()),
        ticket: Some(
            "9c1e0000000000000000000000000077/00112233445566778899aabbccddeeff".to_owned(),
        ),
        parent: Some(OWNER.to_owned()),
        ticket_key: Some("NXS-323".to_owned()),
        ..owner()
    }
}

#[test]
fn list_is_a_table_with_sessions_under_their_parent_and_a_footer() {
    let screen = Printed::All(vec![coder(), owner()]).pretty(&style(false));

    assert_eq!(
        screen,
        "ROLE   MEMBER     KIND     TICKET   TAG\n\
         owner  a91f…02    device   –        NXS\n\
         coder  └ 3e0d…9a  session  NXS-323  NXS\n\
         \n2 members · 1 session on a ticket\n"
    );
}

#[test]
fn a_session_of_a_session_is_indented_further_and_a_ticket_without_a_key_is_its_short_id() {
    let mut nested = coder();
    nested.member = "4f00000000000000000000000000000000000000000000000000000000000055".to_owned();
    nested.parent = Some(PM.to_owned());
    nested.ticket_key = None;
    let mut session_pm = pm();
    session_pm.parent = Some(OWNER.to_owned());

    let screen = Printed::All(vec![owner(), session_pm, nested]).pretty(&style(false));

    let lines: Vec<&str> = screen.lines().collect();
    assert!(lines[2].contains("└ b7c4…11"), "{screen}");
    assert!(lines[3].contains("  └ 4f00…55"), "{screen}");
    assert!(lines[3].contains("0011…ff"), "{screen}");
    assert_eq!(lines[5], "3 members · 1 session on a ticket");
}

#[test]
fn list_without_sessions_on_a_ticket_counts_only_members() {
    let screen = Printed::All(vec![owner()]).pretty(&style(false));

    assert!(screen.ends_with("\n1 member\n"), "{screen}");
}

#[test]
fn verbose_list_adds_the_account_fields_and_the_full_ids() {
    let wide = Style {
        width: 250,
        ..style(true)
    };
    let screen = Printed::All(vec![owner()]).pretty(&wide);

    let lines: Vec<&str> = screen.lines().collect();
    assert_eq!(
        lines[0].split_whitespace().collect::<Vec<_>>(),
        ["ROLE", "MEMBER", "KIND", "TICKET", "TAG", "SHARED", "ACCOUNT", "IDENTITY"]
    );
    assert!(lines[1].contains(OWNER), "{screen}");
    assert!(lines[1].contains(ACCOUNT), "{screen}");
    assert!(lines[1].contains(" no "), "{screen}");
    assert!(lines[1].contains(&IDENTITY[..20]), "{screen}");
}

#[test]
fn the_default_list_hides_the_account_fields() {
    let screen = Printed::All(vec![owner()]).pretty(&style(false));

    assert!(!screen.contains(ACCOUNT), "{screen}");
    assert!(!screen.contains("IDENTITY"), "{screen}");
    assert!(!screen.contains(OWNER), "{screen}");
}

#[test]
fn a_write_is_one_tick_line_then_the_members_fields() {
    let added = Printed::One(Verb::Add.with(coder())).pretty(&style(false));
    let removed = Printed::One(Verb::Remove.with(pm())).pretty(&style(false));
    let retagged = Printed::One(Verb::Retag.with(owner())).pretty(&style(false));

    assert_eq!(
        added,
        "✓ added member 3e0d…9a\n\
         \n  role    coder\
         \n  kind    session\
         \n  parent  a91f…02\
         \n  ticket  NXS-323\
         \n  tag     NXS\n"
    );
    assert!(
        removed.starts_with("✓ removed member b7c4…11\n\n"),
        "{removed}"
    );
    assert!(
        retagged.starts_with("✓ retagged member a91f…02 to NXS\n\n"),
        "{retagged}"
    );
}

#[test]
fn a_verbose_write_adds_the_full_id_and_the_account_fields() {
    let screen = Printed::One(Verb::Add.with(owner())).pretty(&style(true));

    assert!(
        screen.contains(&format!("  member            {OWNER}\n")),
        "{screen}"
    );
    assert!(screen.contains("  tag_shared        no\n"), "{screen}");
    assert!(
        screen.contains(&format!("  account           {ACCOUNT}\n")),
        "{screen}"
    );
    assert!(
        screen.contains(&format!("  account_identity  {IDENTITY}\n")),
        "{screen}"
    );
}

#[test]
fn pair_prints_the_response_whole_on_a_line_of_its_own() {
    let response = format!("ncdb-pair-{}", "x".repeat(300));

    let screen = Printed::Paired {
        response: response.clone(),
    }
    .pretty(&style(false));

    assert_eq!(
        screen,
        format!(
            "✓ paired pm's session into this account\n\n{response}\n\nhand the response to pm, who completes its pairing with: nxs session complete-pairing <response>\n"
        )
    );
}

#[test]
fn the_tickets_key_is_cyan_with_colour() {
    let coloured = Style {
        color: true,
        ..style(false)
    };

    let screen = Printed::All(vec![owner(), coder()]).pretty(&coloured);

    assert!(screen.contains("\x1b[36mNXS-323\x1b[0m"), "{screen:?}");
}

#[test]
fn text_from_the_space_prints_with_its_control_characters_escaped() {
    let hostile = "r\x1b[2J\x1b]0;x\x07o\u{202e}le\u{61c} Grüße 🙂";
    let row = Row {
        role: Some(hostile.to_owned()),
        tag: Some(hostile.to_owned()),
        ..owner()
    };

    let text = crate::output::Format::Pretty(style(true)).render(&Printed::All(vec![row]));

    for raw in ["\x1b[2J", "\x1b]", "\x07", "\u{202e}", "\u{61c}"] {
        assert!(
            !text.contains(raw),
            "{raw:?} reached the terminal in {text:?}"
        );
    }
    assert!(text.contains("r\\u{1b}[2J"), "{text}");
    assert!(text.contains("Grüße 🙂"), "{text}");
}

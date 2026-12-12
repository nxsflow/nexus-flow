//! The screens of `nxs session` (NXS-333, G1): `start` and `complete-pairing` a `✓` line with the
//! session's id in full, since `NXS_SESSION` takes it, then the invitation whole on a line of its
//! own and what to do with it; `invitation` the same without the `✓`; `end` one `✓` line.

use super::{Printed, Verb};
use crate::output::{Render, Style};

const SESSION: &str = "5d6e0000000000000000000000000033";
const MEMBER: &str = "3e0d00000000000000000000000000000000000000000000000000000000009a";

fn style(verbose: bool) -> Style {
    Style {
        color: false,
        width: 100,
        verbose,
        now: 0,
    }
}

fn invitation() -> String {
    format!("ncdb-invite-{}", "y".repeat(300))
}

fn started(verb: Verb, member: Option<&str>) -> Printed {
    Printed::Started {
        session: SESSION.to_owned(),
        member: member.map(str::to_owned),
        invitation: invitation(),
        verb,
    }
}

#[test]
fn start_is_a_tick_the_invitation_whole_and_what_to_do() {
    assert_eq!(
        started(Verb::Start, None).pretty(&style(false)),
        format!(
            "✓ started session {SESSION}\n\
             \n  member  known once pm has added it\n\
             \n{}\n\
             \nhand the invitation to pm, who adds it with: nxs member add <invitation> --role <role>\
             \nrun nxs as this session with: NXS_SESSION={SESSION}\n",
            invitation()
        )
    );
}

#[test]
fn complete_pairing_ticks_and_invitation_prints_it_again_without_one() {
    let paired = started(Verb::CompletePairing, Some(MEMBER)).pretty(&style(false));
    let again = started(Verb::Invitation, Some(MEMBER)).pretty(&style(false));

    assert!(
        paired.starts_with(&format!(
            "✓ paired session {SESSION}\n\n  member  3e0d…9a\n"
        )),
        "{paired}"
    );
    assert!(
        again.starts_with(&format!("session {SESSION}\n\n  member  3e0d…9a\n")),
        "{again}"
    );
    assert!(again.contains(&format!("\n{}\n", invitation())), "{again}");
}

#[test]
fn verbose_shows_the_member_in_full() {
    let screen = started(Verb::Start, Some(MEMBER)).pretty(&style(true));

    assert!(
        screen.contains(&format!("  member  {MEMBER}\n")),
        "{screen}"
    );
}

#[test]
fn pairing_start_prints_the_request_whole_and_the_next_steps() {
    let request = format!("ncdb-invite-{}", "z".repeat(300));
    let screen = Printed::PairingStarted {
        session: SESSION.to_owned(),
        member: None,
        pairing_request: request.clone(),
    }
    .pretty(&style(false));

    assert_eq!(
        screen,
        format!(
            "✓ started pm's session {SESSION}, open for pairing\n\
             \n{request}\n\
             \nhand the pairing request to the developer, who answers it on a device with: nxs member pair <request>\
             \nthen run: NXS_SESSION={SESSION} nxs session complete-pairing <response>\n"
        )
    );
}

#[test]
fn end_is_one_tick_line() {
    let screen = Printed::Ended {
        session: SESSION.to_owned(),
    }
    .pretty(&style(false));

    assert_eq!(
        screen,
        format!("✓ ended session {SESSION}: its database and keys are deleted\n")
    );
}

#[test]
fn pairing_start_in_markdown_names_the_member() {
    let markdown = Printed::PairingStarted {
        session: SESSION.to_owned(),
        member: Some(MEMBER.to_owned()),
        pairing_request: "ncdb-invite-z".to_owned(),
    }
    .markdown();

    assert!(
        markdown.starts_with(&format!(
            "- session `{SESSION}`\n- member `{MEMBER}`\n- pairing request `ncdb-invite-z`\n"
        )),
        "{markdown}"
    );
}

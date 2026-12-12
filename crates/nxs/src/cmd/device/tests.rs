//! The screens of `nxs device join` and `pair` (NXS-333, G1): the state as the first line, the
//! member and the account's fingerprint aligned, the code whole on a line of its own, and the
//! next step; the account identity only with `-v`.

use super::Printed;
use crate::output::{Render, Style};

const MEMBER: &str = "a91f000000000000000000000000000000000000000000000000000000000002";
const FINGERPRINT: &str = "SHA256:abcd";
const IDENTITY: &str = "1d0e000000000000000000000000000000000000000000000000000000000044";

fn style(verbose: bool) -> Style {
    Style {
        color: false,
        width: 100,
        verbose,
        now: 0,
    }
}

fn code(prefix: &str) -> String {
    format!("{prefix}-{}", "q".repeat(300))
}

#[test]
fn a_waiting_join_prints_the_invitation_and_the_next_steps() {
    let screen = Printed::Joining {
        member_id: MEMBER.to_owned(),
        account_fingerprint: None,
        account_identity: None,
        state: "waiting",
        invitation: code("ncdb-invite"),
    }
    .pretty(&style(false));

    assert_eq!(
        screen,
        format!(
            "○ waiting to be paired\n\
             \n{}\n\
             \npair it on a device of your account with: nxs device pair <invitation>\
             \nthen run here: nxs device join --answer <code>\n",
            code("ncdb-invite")
        )
    );
}

#[test]
fn a_completed_join_ticks_and_shows_the_member_and_the_fingerprint() {
    let joined = Printed::Joining {
        member_id: MEMBER.to_owned(),
        account_fingerprint: Some(FINGERPRINT.to_owned()),
        account_identity: Some(IDENTITY.to_owned()),
        state: "paired",
        invitation: code("ncdb-invite"),
    };

    let screen = joined.pretty(&style(false));
    let verbose = joined.pretty(&style(true));

    assert_eq!(
        screen,
        format!(
            "✓ this device belongs to the account\n\
             \n  member       a91f…02\
             \n  fingerprint  {FINGERPRINT}\n\
             \n{}\n\
             \nan admin of a space it is not in yet adds it with: nxs member add <invitation>\n",
            code("ncdb-invite")
        )
    );
    assert!(
        verbose.contains(&format!("  member       {MEMBER}\n")),
        "{verbose}"
    );
    assert!(
        verbose.contains(&format!("  identity     {IDENTITY}\n")),
        "{verbose}"
    );
}

#[test]
fn pair_ticks_and_prints_the_answer_whole() {
    let screen = Printed::Paired {
        member_id: MEMBER.to_owned(),
        account_fingerprint: Some(FINGERPRINT.to_owned()),
        account_identity: Some(IDENTITY.to_owned()),
        state: "paired",
        answer: code("ncdb-pair"),
    }
    .pretty(&style(false));

    assert_eq!(
        screen,
        format!(
            "✓ paired the new device\n\
             \n  member       a91f…02\
             \n  fingerprint  {FINGERPRINT}\n\
             \n{}\n\
             \nhand the answer to the new device, which completes its pairing with: nxs device join --answer <code>\n",
            code("ncdb-pair")
        )
    );
}

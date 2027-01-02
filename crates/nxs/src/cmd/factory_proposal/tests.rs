//! `nxs factory proposals` and `nxs factory proposal` in a terminal (NXS-700): local times to the
//! minute, the member's short id, the status in its colour, and the diff against the text as it
//! stands in colour without fences. `--md` and `--json` print the same bytes as before.

use nexus_flow_facade::{FactoryProposal, FactoryProposalDetail, FactoryProposalStatus};

use super::screen::{proposals, shown};
use super::{Proposal, Proposals, Shown};
use crate::output::{Format, Style, Zone};

/// One hour east of UTC, so 08:30Z is told as 09:30.
const EAST: Zone = Zone::Fixed(3600);

const PM: &str = "a91f3c0e5b7d2946e8c1f0a3b5d7e9c2a4f6b8d0e2c4a6f8b0d2e4c6a8f0b202";
const PERSON: &str = "5e0c88b1d2f4a6c8e0b2d4f6a8c0e2b4d6f8a0c2e4b6d8f0a2c4e6b8d0f2a47c";

fn style(color: bool) -> Style {
    Style {
        color,
        width: 100,
        verbose: false,
        now: 0,
    }
}

fn open() -> FactoryProposal {
    FactoryProposal {
        key: "FP-4".to_owned(),
        target: "config".to_owned(),
        base_version: Some("0c3e9b1a44d2f871".to_owned()),
        body: "# Config\n\nBase branch: main.\n\nReviews: two, one of them a person.\n".to_owned(),
        why: "The base branch is main again.\nv2 was merged into it.".to_owned(),
        ticket: Some("NXS-700".to_owned()),
        status: FactoryProposalStatus::Open,
        status_at: None,
        status_by: None,
        status_comment: None,
        created_at: "2027-01-02T08:30:00.5Z".to_owned(),
        created_by: PM.to_owned(),
    }
}

fn declined() -> FactoryProposal {
    FactoryProposal {
        key: "FP-2".to_owned(),
        target: "role:coder".to_owned(),
        base_version: None,
        body: "# Coder\n".to_owned(),
        why: "A role for the coder.".to_owned(),
        ticket: None,
        status: FactoryProposalStatus::Declined,
        status_at: Some("2027-01-01T16:45:10.000001Z".to_owned()),
        status_by: Some(PERSON.to_owned()),
        status_comment: Some("The role exists already.".to_owned()),
        created_at: "2027-01-01T11:00:00Z".to_owned(),
        created_by: PM.to_owned(),
    }
}

fn list() -> Proposals {
    Proposals {
        proposals: vec![declined(), open()]
            .into_iter()
            .map(Proposal::from)
            .collect(),
    }
}

fn detail() -> Shown {
    Shown::from(FactoryProposalDetail {
        proposal: open(),
        current_version: Some("0c3e9b1a44d2f871".to_owned()),
        diff: Some(
            "@@ -1,3 +1,3 @@\n # Config\n \n-Base branch: v2.\n+Base branch: main.\n".to_owned(),
        ),
    })
}

fn golden(name: &str) -> String {
    let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/golden")
        .join(name);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// `text` with each escape character written `\e`, as the golden files hold it.
fn visible(text: &str) -> String {
    text.replace('\x1b', "\\e")
}

#[test]
fn markdown_and_json_print_the_same_bytes_as_before() {
    assert_eq!(Format::Md.render(&list()), golden("factory-proposals.md"));
    assert_eq!(
        Format::Json.render(&list()),
        golden("factory-proposals.json")
    );
    assert_eq!(Format::Md.render(&detail()), golden("factory-proposal.md"));
    assert_eq!(
        Format::Json.render(&detail()),
        golden("factory-proposal.json")
    );
}

#[test]
fn proposals_show_local_times_short_member_ids_and_the_status() {
    let out = proposals(&list(), &style(false), EAST);
    assert_eq!(out, golden("factory-proposals.pretty"));
}

#[test]
fn a_proposal_shows_its_diff_in_colour_without_fences() {
    let out = shown(&detail(), &style(true), EAST);
    assert_eq!(visible(&out), golden("factory-proposal.pretty"));
}

#[test]
fn a_decided_proposal_says_who_decided_it_and_why() {
    let decided = Shown::from(FactoryProposalDetail {
        proposal: declined(),
        current_version: None,
        diff: None,
    });
    let out = shown(&decided, &style(false), EAST);
    assert!(
        out.contains("  declined 2027-01-01 17:45 by 5e0c…7c: The role exists already.\n"),
        "{out}"
    );
    assert!(
        out.contains(
            "The factory space is not held here, so the text as it stands is not compared."
        ),
        "{out}"
    );
}

#[test]
fn control_characters_from_another_member_are_escaped() {
    let mut hostile = open();
    hostile.why = "Fine.\x1b[2J\u{202e}".to_owned();
    hostile.key = "FP-9\x1b[0m".to_owned();
    hostile.created_at = "soon\x1b[2J".to_owned();
    hostile.created_by = "\x1b[8mx".to_owned();
    let record = Proposals {
        proposals: vec![Proposal::from(hostile.clone())],
    };
    let out = proposals(&record, &style(false), EAST);
    assert!(
        !out.contains('\x1b') && !out.contains('\u{202e}'),
        "{out:?}"
    );
    let out = shown(
        &Shown::from(FactoryProposalDetail {
            proposal: hostile,
            current_version: None,
            diff: Some("@@ -1 +1 @@\n-a\n+b\x1b[31m\n".to_owned()),
        }),
        &style(false),
        EAST,
    );
    assert!(
        !out.contains('\x1b') && !out.contains('\u{202e}'),
        "{out:?}"
    );
}

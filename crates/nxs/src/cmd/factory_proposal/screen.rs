//! `nxs factory proposals`, `nxs factory proposal` and the proposal that `propose`, `decline` and
//! `withdraw` print, in a terminal (NXS-700): the local time to the minute, the member's short
//! id, the status in its colour, and the diff against the text as it stands in colour without
//! fences. What a member wrote is printed through [`printable`], so it cannot steer the terminal.

use super::{Proposal, Proposals, Shown};
use crate::cmd::pretty::{diff, printable, short};
use crate::output::{Style, Zone};

/// The indent of a proposal's reason and lines.
const INDENT: &str = "  ";

/// The indent of a proposal's diff.
const DIFF_INDENT: &str = "    ";

/// `record` as `proposals` prints it in a terminal, its times told in `zone`.
pub(super) fn proposals(record: &Proposals, style: &Style, zone: Zone) -> String {
    if record.proposals.is_empty() {
        return "No proposal.\n".to_owned();
    }
    let mut rows = vec![["  Key", "Target", "Status", "Proposed", "By", "Why"]
        .map(|h| style.dim(h))
        .to_vec()];
    for p in &record.proposals {
        rows.push(vec![
            format!("  {}", style.key(&printable(&p.key))),
            printable(&p.target),
            status(style, p.status),
            printable(&style.local_in(&p.created_at, zone)),
            short(style, &printable(&p.created_by)),
            printable(p.why.lines().next().unwrap_or_default()),
        ]);
    }
    format!(
        "{}\n\n{}{}",
        style.title(&format!("Proposals ({})", record.proposals.len())),
        style.table(&rows),
        style.footer("Print a proposal: nxs factory proposal <key>")
    )
}

/// `proposal` as a screen shows it: its key, target and status; its reason; who proposed it and
/// when, against which version, and its ticket; and who decided it, when and why.
pub(super) fn proposal(proposal: &Proposal, style: &Style, zone: Zone) -> String {
    let mut text = format!(
        "{}  {}  {}\n",
        style.key(&printable(&proposal.key)),
        printable(&proposal.target),
        status(style, proposal.status)
    );
    for line in proposal.why.lines() {
        text.push_str(format!("{INDENT}{}", printable(line)).trim_end());
        text.push('\n');
    }
    let mut proposed = format!(
        "proposed {} by {}, {}",
        style.local_in(&proposal.created_at, zone),
        short(style, &proposal.created_by),
        match &proposal.base_version {
            Some(base) => format!("against version {base}"),
            None => "against no text".to_owned(),
        }
    );
    if let Some(ticket) = &proposal.ticket {
        proposed.push_str(&format!(" · ticket {ticket}"));
    }
    text.push_str(&format!("{INDENT}{}\n", style.dim(&printable(&proposed))));
    if let (Some(at), Some(by)) = (&proposal.status_at, &proposal.status_by) {
        let mut decided = format!(
            "{} {} by {}",
            status(style, proposal.status),
            printable(&style.local_in(at, zone)),
            short(style, &printable(by))
        );
        if let Some(comment) = &proposal.status_comment {
            decided.push_str(&format!(": {}", printable(comment)));
        }
        text.push_str(&format!("{INDENT}{decided}\n"));
    }
    text
}

/// `record` as `proposal` prints it in a terminal, its times told in `zone`.
pub(super) fn shown(record: &Shown, style: &Style, zone: Zone) -> String {
    let mut text = proposal(&record.proposal, style, zone);
    text.push('\n');
    match &record.diff {
        Some(d) if d.is_empty() => text.push_str("It changes nothing in the text as it stands.\n"),
        Some(d) => {
            text.push_str(&style.dim("Against the text as it stands:"));
            text.push('\n');
            text.push_str(&diff(style, d, DIFF_INDENT));
        }
        None => text.push_str(
            "The factory space is not held here, so the text as it stands is not compared.\n",
        ),
    }
    text
}

/// A proposal's status in its colour: open plain, accepted green, declined red, withdrawn dim.
fn status(style: &Style, status: &str) -> String {
    match status {
        "accepted" => style.ok(status),
        "declined" => style.failed(status),
        "withdrawn" => style.dim(status),
        other => other.to_owned(),
    }
}

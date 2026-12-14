//! The screens of `nxs member` (NXS-333, card B9 and G1): `list` as a table of role, member, kind,
//! ticket and tag, sessions under their parent, the account fields only with `-v`, and a footer;
//! a write as one `✓` line and the member's fields aligned; `pair` its response in full.

use super::{Changed, Printed, Row, Verb};
use crate::cmd::pretty::{count, fields, short};
use crate::output::Style;

/// `printed` as the pretty format prints it.
pub fn printed(printed: &Printed, style: &Style) -> String {
    match printed {
        Printed::All(rows) => list(rows, style),
        Printed::One(changed) => one(changed, style),
        Printed::Requests(requests) => crate::output::Render::markdown(requests),
        Printed::Paired { response } => format!(
            "{}\n\n{response}\n\n{}",
            style.ok("✓ paired pm's session into this account"),
            style.hint(
                "hand the response to pm, who completes its pairing with",
                "nxs session complete-pairing <response>"
            )
        ),
    }
}

/// The members as a table, each session under the member that started it, and a footer.
fn list(rows: &[Row], style: &Style) -> String {
    let mut header = vec!["ROLE", "MEMBER", "KIND", "TICKET", "TAG"];
    if style.verbose {
        header.extend(["SHARED", "ACCOUNT", "IDENTITY"]);
    }
    let mut table = vec![header.into_iter().map(|h| style.dim(h)).collect()];
    for (depth, row) in tree(rows) {
        let indent = match depth {
            0 => String::new(),
            d => format!("{}└ ", "  ".repeat(d - 1)),
        };
        let mut cells = vec![
            or_dash(style, row.role.as_deref().map(|r| style.key(r))),
            format!("{indent}{}", short(style, &row.member)),
            kind(row).to_owned(),
            or_dash(style, ticket(row, style)),
            or_dash(style, row.tag.clone()),
        ];
        if style.verbose {
            cells.extend([
                yes_no(row.tag_shared).to_owned(),
                row.account.clone(),
                or_dash(style, row.account_identity.clone()),
            ]);
        }
        table.push(cells);
    }
    let sessions = rows
        .iter()
        .filter(|r| r.kind == "subAgent" && r.ticket.is_some())
        .count() as u64;
    let mut footer = count(rows.len() as u64, "member", "members");
    if sessions > 0 {
        footer.push_str(&format!(
            " · {} on a ticket",
            count(sessions, "session", "sessions")
        ));
    }
    let mut text = style.table(&table);
    text.push_str(&style.footer(&footer));
    text
}

/// `rows` in the order the list shows them, each with its depth: a member whose parent is not
/// listed first, then the members it started under it.
fn tree(rows: &[Row]) -> Vec<(usize, &Row)> {
    let listed = |id: &str| rows.iter().any(|r| r.member == id);
    let mut ordered = Vec::new();
    let mut stack: Vec<(usize, &Row)> = rows
        .iter()
        .filter(|r| !r.parent.as_deref().is_some_and(listed))
        .rev()
        .map(|r| (0, r))
        .collect();
    while let Some((depth, row)) = stack.pop() {
        if ordered
            .iter()
            .any(|(_, r): &(usize, &Row)| r.member == row.member)
        {
            continue;
        }
        ordered.push((depth, row));
        stack.extend(
            rows.iter()
                .filter(|r| r.parent.as_deref() == Some(row.member.as_str()))
                .rev()
                .map(|r| (depth + 1, r)),
        );
    }
    ordered
}

/// A member's write: one `✓` line, then its fields.
fn one(changed: &Changed, style: &Style) -> String {
    let row = &changed.row;
    let member = short(style, &row.member);
    let what = match changed.verb {
        Verb::Add => format!("✓ added member {member}"),
        Verb::Remove => format!("✓ removed member {member}"),
        Verb::Retag => format!(
            "✓ retagged member {member} to {}",
            row.tag.as_deref().unwrap_or("–")
        ),
    };
    let mut shown: Vec<(&str, String)> = Vec::new();
    if style.verbose {
        shown.push(("member", row.member.clone()));
    }
    if let Some(role) = &row.role {
        shown.push(("role", role.clone()));
    }
    shown.push(("kind", kind(row).to_owned()));
    if let Some(parent) = &row.parent {
        shown.push(("parent", short(style, parent)));
    }
    if let Some(ticket) = ticket(row, style) {
        shown.push(("ticket", ticket));
    }
    if let Some(tag) = &row.tag {
        shown.push(("tag", tag.clone()));
    }
    if style.verbose {
        shown.push(("tag_shared", yes_no(row.tag_shared).to_owned()));
        shown.push(("account", row.account.clone()));
        if let Some(identity) = &row.account_identity {
            shown.push(("account_identity", identity.clone()));
        }
    }
    format!("{}\n\n{}", style.ok(&what), fields(style, &shown))
}

/// A member's kind as a person names it: a sub-agent is a session.
fn kind(row: &Row) -> &'static str {
    match row.kind {
        "subAgent" => "session",
        kind => kind,
    }
}

/// A member's ticket: its key when this space holds it, else its object id shortened.
fn ticket(row: &Row, style: &Style) -> Option<String> {
    let reference = row.ticket.as_deref()?;
    Some(match &row.ticket_key {
        Some(key) => style.ticket(key),
        None => short(style, reference.rsplit('/').next().unwrap_or(reference)),
    })
}

fn or_dash(style: &Style, value: Option<String>) -> String {
    value.unwrap_or_else(|| style.dim("–"))
}

fn yes_no(value: bool) -> &'static str {
    if value {
        "yes"
    } else {
        "no"
    }
}

//! The screens of `nxs request list` and `show` (NXS-333, card B10): `list` grouped into
//! incoming and outgoing, each request a row of key, `from → to`, status sign and title with its
//! comment count and age dimmed; `show` a header line, the title, the body, the thread as a
//! conversation and the linked tickets, or a hint to link one.

use super::{Entry, Listed, Row, Shown, Ticket};
use crate::cmd::pretty::{count, fields, short, Paint};
use crate::output::Style;

/// The groups of `list`, in order, by direction.
const GROUPS: [(&str, &str); 3] = [
    ("incoming", "Incoming"),
    ("outgoing", "Outgoing"),
    ("other", "Other"),
];

/// `listed` as the pretty format prints it.
pub fn listed(listed: &Listed, style: &Style) -> String {
    if listed.0.is_empty() {
        return format!("{}\n", style.dim("no requests"));
    }
    let mut groups = Vec::new();
    for (direction, heading) in GROUPS {
        let rows: Vec<Vec<String>> = listed
            .0
            .iter()
            .filter(|row| row.direction == direction)
            .map(|row| {
                vec![
                    format!("  {}", style.key(&row.key)),
                    route(row),
                    status(style, row.status),
                    format!("{}  {}", row.title, style.dim(&age(row, style))),
                ]
            })
            .collect();
        if !rows.is_empty() {
            groups.push(format!("{}\n{}", style.key(heading), style.table(&rows)));
        }
    }
    groups.join("\n")
}

/// `shown` as the pretty format prints it.
pub fn shown(shown: &Shown, style: &Style) -> String {
    let row = &shown.row;
    let mut text = format!(
        "{}  {}  {}\n{}\n",
        style.key(&row.key),
        route(row),
        status(style, row.status),
        style.title(&row.title)
    );
    if let Some(goal) = &row.goal {
        let focus = if goal.in_focus { ", in focus" } else { "" };
        text.push_str(&style.dim(&format!("for the goal {}{focus}", goal.title)));
        text.push('\n');
    }
    if style.verbose {
        text.push('\n');
        text.push_str(&fields(
            style,
            &[
                ("id", row.id.clone()),
                ("opened by", row.opened_by.clone()),
                ("opened", row.opened_at.clone()),
                ("status set", row.status_at.clone()),
            ],
        ));
    }
    if !shown.body.trim().is_empty() {
        text.push_str(&format!("\n{}\n", shown.body.trim_end()));
    }
    if !shown.thread.is_empty() {
        text.push_str(&format!("\n{}\n", style.key("Thread")));
        text.push_str(&thread(&shown.thread, style));
    }
    match &shown.tickets {
        None => {}
        Some(tickets) if tickets.is_empty() => {
            text.push('\n');
            text.push_str(&style.hint(
                "link one",
                &format!("nxs request link {} <ticket>", row.key),
            ));
        }
        Some(tickets) => {
            text.push_str(&format!("\n{}\n", style.key("Tickets")));
            text.push_str(&self::tickets(tickets, style));
        }
    }
    text
}

/// The thread as a conversation: when, who, and what, a body's further lines under its first.
fn thread(entries: &[Entry], style: &Style) -> String {
    let whens: Vec<String> = entries.iter().map(|e| style.ago(&e.at)).collect();
    let authors: Vec<String> = entries.iter().map(|e| short(style, &e.author)).collect();
    let when_width = whens.iter().map(|w| w.chars().count()).max().unwrap_or(0);
    let author_width = authors.iter().map(|a| a.chars().count()).max().unwrap_or(0);
    let mut text = String::new();
    for ((entry, when), author) in entries.iter().zip(&whens).zip(&authors) {
        let mut lines: Vec<String> = Vec::new();
        if let Some(status) = entry.status {
            lines.push(format!("→ {status}"));
        }
        lines.extend(entry.body.trim_end().lines().map(str::to_owned));
        let lead = format!(
            "  {}  {}  ",
            style.dim(&pad(when, when_width)),
            pad(author, author_width)
        );
        let under = " ".repeat(2 + when_width + 2 + author_width + 2);
        if lines.is_empty() {
            lines.push(String::new());
        }
        for (i, line) in lines.iter().enumerate() {
            let start = if i == 0 { &lead } else { &under };
            text.push_str(format!("{start}{line}").trim_end());
            text.push('\n');
        }
    }
    text
}

/// The repository's tickets for the request: id, title, relation, and whether done and on main.
fn tickets(tickets: &[Ticket], style: &Style) -> String {
    let rows: Vec<Vec<String>> = tickets
        .iter()
        .map(|ticket| {
            let mut state = vec![ticket.relation.clone()];
            if ticket.done == Some(true) {
                state.push("done".to_owned());
            }
            if ticket.on_main == Some(true) {
                state.push("on main".to_owned());
            }
            vec![
                format!("  {}", short(style, &ticket.id)),
                ticket.title.clone(),
                state.join(" · "),
            ]
        })
        .collect();
    style.table(&rows)
}

/// `from → to`.
fn route(row: &Row) -> String {
    format!("{} → {}", row.from.name, row.to.name)
}

/// A request's status with its sign and colour.
fn status(style: &Style, status: &str) -> String {
    match status {
        "open" => "○ open".to_owned(),
        "accepted" => style.yellow("● accepted"),
        "done" => style.green("✓ done"),
        "declined" => style.red("✗ declined"),
        other => other.to_owned(),
    }
}

/// The comment count, when there are comments, and the request's age.
fn age(row: &Row, style: &Style) -> String {
    let opened = style.ago(&row.opened_at);
    if row.comments == 0 {
        opened
    } else {
        format!(
            "{} · {opened}",
            count(u64::from(row.comments), "comment", "comments")
        )
    }
}

/// `text` padded with spaces to `width` characters.
fn pad(text: &str, width: usize) -> String {
    format!(
        "{text}{}",
        " ".repeat(width.saturating_sub(text.chars().count()))
    )
}

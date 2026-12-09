//! How `nxs decision` and `nxs prime` print for a person (NXS-332, cards B5 and B6). The index
//! is a list under "Decisions in force (n)": the dim date, the ticket in cyan, the title wrapped in
//! its column, and below it the dim key `show` takes; the superseded decisions follow in a dim group
//! of their own, and a hint ends the list. A decision in full reads as a page: its title bold and
//! underlined, a dim line of its fields and its state, "Why" and "Instead of" as sections, its
//! topics and links aligned, and its body wrapped to the width.

use super::{handles, Full, Line, LinkedRow};
use crate::output::Style;

/// The columns a wrapped text keeps however narrow the terminal is.
const NARROWEST: usize = 20;

/// The index lines `lines` as a list: the decisions in force first, then the superseded ones.
pub fn index(lines: &[Line], style: &Style) -> String {
    let (in_force, superseded): (Vec<&Line>, Vec<&Line>) =
        lines.iter().partition(|l| l.superseded_by.is_empty());
    let tickets = lines
        .iter()
        .map(|l| l.tickets.chars().count())
        .max()
        .unwrap_or(0);
    let mut text = format!("Decisions in force ({})\n", in_force.len());
    if !in_force.is_empty() {
        text.push('\n');
    }
    for line in &in_force {
        text.push_str(&row(line, tickets, false, style));
    }
    if !superseded.is_empty() {
        text.push('\n');
        text.push_str(&style.dim(&format!("Superseded ({})", superseded.len())));
        text.push_str("\n\n");
        for line in &superseded {
            text.push_str(&row(line, tickets, true, style));
        }
    }
    if !lines.is_empty() {
        text.push('\n');
        text.push_str(&style.hint("read one", "nxs decision show <handle>"));
    }
    text
}

/// One decision of the index: the date, the tickets padded to `tickets` columns and the title
/// wrapped in what is left, then the key, the id with `-v`, and the note on its state below the
/// title. A superseded row is dim throughout.
fn row(line: &Line, tickets: usize, superseded: bool, style: &Style) -> String {
    let indent = 2 + line.date.chars().count() + 2 + tickets + 2;
    let room = style.width.saturating_sub(indent).max(NARROWEST);
    let pad = " ".repeat(tickets - line.tickets.chars().count());
    let ticket = if superseded {
        style.dim(&line.tickets)
    } else {
        style.ticket(&line.tickets)
    };
    let title = |text: &str| {
        if superseded {
            style.dim(text)
        } else {
            text.to_owned()
        }
    };
    let margin = " ".repeat(indent);
    let mut text = String::new();
    for (i, part) in wrap(&line.title, room).iter().enumerate() {
        if i == 0 {
            text.push_str(&format!(
                "  {}  {ticket}{pad}  {}\n",
                style.dim(&line.date),
                title(part)
            ));
        } else {
            text.push_str(&format!("{margin}{}\n", title(part)));
        }
    }
    let mut below = vec![line.key.clone()];
    if style.verbose && line.key != line.id {
        below.push(line.id.clone());
    }
    if !line.superseded_by.is_empty() {
        below.push(format!("superseded by {}", handles(&line.superseded_by)));
    }
    if line.on_main == Some(false) {
        below.push("not yet on main".to_owned());
    }
    for note in below {
        text.push_str(&format!(
            "{margin}{}\n",
            style.dim(&style.truncate(&note, room))
        ));
    }
    text
}

/// The decisions `decisions` in full, each as [`page`] prints it, separated by a dim rule.
pub fn pages(decisions: &[Full], style: &Style) -> String {
    let rule = format!("\n{}\n\n", style.dim(&"─".repeat(style.width)));
    decisions
        .iter()
        .map(|d| page(d, style))
        .collect::<Vec<_>>()
        .join(&rule)
}

/// The decision `d` as a page.
pub fn page(d: &Full, style: &Style) -> String {
    let width = style.width.max(NARROWEST);
    let mut text: String = wrap(&d.title, width)
        .iter()
        .map(|line| format!("{}\n", style.title(line)))
        .collect();
    text.push_str(&style.dim(&format!(
        "{} · {} · decided by {} · ",
        d.date, d.tickets, d.decided_by
    )));
    if d.superseded_by.is_empty() {
        text.push_str(&style.ok("in force"));
    } else {
        text.push_str(&style.dim(&format!("superseded by {}", handles(&d.superseded_by))));
    }
    if d.on_main == Some(false) {
        text.push_str(&style.dim(" · not yet on main"));
    }
    text.push('\n');
    for (heading, body) in [("Why", &d.why), ("Instead of", &d.instead_of)] {
        text.push_str(&format!("\n{}\n", style.key(heading)));
        for line in wrap(body, width.saturating_sub(2).max(NARROWEST)) {
            text.push_str(&format!("  {line}\n"));
        }
    }
    text.push('\n');
    text.push_str(&fields(d, style));
    if !d.body.trim().is_empty() {
        text.push('\n');
        text.push_str(&body(&d.body, width));
    }
    text
}

/// The page's fields, their names aligned: the topics joined by " · ", the decisions it
/// supersedes and is superseded by, its pull request, and with `-v` its object id and author.
fn fields(d: &Full, style: &Style) -> String {
    let mut rows = vec![("Topics", d.topics.join(" · "))];
    let linked = |list: &[LinkedRow]| (!list.is_empty()).then(|| handles(list));
    if let Some(handles) = linked(&d.supersedes) {
        rows.push(("Supersedes", handles));
    }
    if let Some(handles) = linked(&d.superseded_by) {
        rows.push(("Superseded by", handles));
    }
    if let Some(pr) = &d.pr {
        rows.push(("PR", pr.clone()));
    }
    if style.verbose {
        rows.push(("Id", d.id.clone()));
        rows.push(("Author", d.author.clone()));
    }
    let names = rows.iter().map(|(name, _)| name.len()).max().unwrap_or(0);
    rows.iter()
        .map(|(name, value)| format!("  {name:<names$}  {value}\n"))
        .collect()
}

/// The Markdown body `body` wrapped to `width`: each line on its own, a list item's following
/// lines indented under its text, and a fenced code block left as it is.
fn body(body: &str, width: usize) -> String {
    let mut text = String::new();
    let mut fenced = false;
    for line in body.trim_end().lines() {
        if line.trim_start().starts_with("```") {
            fenced = !fenced;
        }
        if fenced || line.trim_start().starts_with("```") {
            text.push_str(line);
            text.push('\n');
            continue;
        }
        let content = line.trim_start();
        let lead = line.len() - content.len();
        let marker = ["- ", "* ", "> "]
            .iter()
            .find(|m| content.starts_with(**m))
            .map_or(0, |m| m.len());
        let hang = " ".repeat(lead + marker);
        let room = width.saturating_sub(lead + marker).max(NARROWEST);
        for (i, part) in wrap(&content[marker..], room).iter().enumerate() {
            if i == 0 {
                text.push_str(&line[..lead + marker]);
            } else {
                text.push_str(&hang);
            }
            text.push_str(part);
            text.push('\n');
        }
    }
    text
}

/// `text` broken into lines of at most `width` columns, at spaces; a word wider than `width`
/// stands on a line of its own.
fn wrap(text: &str, width: usize) -> Vec<String> {
    let mut lines = Vec::new();
    let mut line = String::new();
    for word in text.split_whitespace() {
        let used = line.chars().count();
        if used > 0 && used + 1 + word.chars().count() > width {
            lines.push(std::mem::take(&mut line));
        }
        if !line.is_empty() {
            line.push(' ');
        }
        line.push_str(word);
    }
    if !line.is_empty() || lines.is_empty() {
        lines.push(line);
    }
    lines
}

#[cfg(test)]
mod tests {
    use super::wrap;

    #[test]
    fn wrap_breaks_at_spaces_and_keeps_a_long_word_whole() {
        assert_eq!(wrap("one two three", 7), ["one two", "three"]);
        assert_eq!(wrap("a verylongword b", 5), ["a", "verylongword", "b"]);
        assert_eq!(wrap("", 5), [""]);
    }
}

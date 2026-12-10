//! `nxs ticket show` in a terminal (NXS-331, card B3): a header line with the key, type,
//! priority, status and holder; the title; the fields that are set in two columns, times told
//! relative to now; the texts under their headings, wrapped to the width and indented two
//! spaces; the relations, the request it is linked to, and the work, one line each; and the notes as a timeline, oldest first.
//! The object id, and an author's whole fingerprint, only with `-v`.

use super::{EdgeRow, NoteRow, Record, WorkRow};
use crate::cmd::ticket::list::shown;
use crate::output::Style;

/// The indent of a text under its heading, and the gap between two columns.
const INDENT: &str = "  ";
/// How many characters of an account's fingerprint the screen shows without `-v`.
const SHORT: usize = 8;

/// `record` as `show` prints it in a terminal.
pub(super) fn screen(record: &Record, style: &Style) -> String {
    let mut text = header(record, style);
    text.push_str(&style.title(&record.row.title));
    text.push('\n');
    let fields = fields(record, style);
    if !fields.is_empty() {
        text.push('\n');
        text.push_str(&fields);
    }
    for (heading, body) in [
        ("Description", record.description.as_str()),
        ("Design", record.design.as_str()),
        ("Done when", record.completion_criterion.as_str()),
        (
            "Closing comment",
            record.closing_comment.as_deref().unwrap_or(""),
        ),
    ] {
        if !body.trim().is_empty() {
            text.push_str(&format!("\n{heading}\n"));
            text.push_str(&wrap(
                body,
                style.width.saturating_sub(INDENT.len()),
                INDENT,
            ));
        }
    }
    let relations = relations(record, style);
    if !relations.is_empty() {
        text.push('\n');
        text.push_str(&style.table(&relations));
    }
    if !record.notes.is_empty() {
        text.push_str("\nNotes\n");
        for note in &record.notes {
            text.push_str(&timeline(note, style));
        }
    }
    text
}

/// `<key>  <type> · <priority> · <status> · held by <holder>`, leaving out what is not set.
fn header(record: &Record, style: &Style) -> String {
    let row = &record.row;
    let mut about = vec![style.kind(&row.kind)];
    if row.priority.is_some() {
        about.push(style.priority(row.priority));
    }
    about.push(style.status(shown(row)));
    if let Some(holder) = &row.assignee {
        about.push(format!("held by {}", holder.name()));
    }
    format!("{}  {}\n", style.key(&row.key), about.join(" · "))
}

/// The fields that are set, two to a line, each its name and its value.
fn fields(record: &Record, style: &Style) -> String {
    let row = &record.row;
    let list = |items: &[String]| (!items.is_empty()).then(|| items.join(", "));
    let ago = |at: &Option<String>| at.as_deref().map(|at| style.ago(at));
    let mut set: Vec<(&str, Option<String>)> = vec![
        ("Parent", row.parent.clone()),
        ("Labels", list(&row.labels)),
        ("Due", row.due.clone()),
        ("Defer until", row.defer_until.clone()),
        ("Resolution", row.resolution.clone()),
        ("Contributes to", list(&record.contributes_to)),
        ("Mentions", list(&record.mentions)),
        ("Mentioned by", list(&record.mentioned_by)),
        ("Created", ago(&row.created_at)),
        ("Updated", ago(&row.updated_at)),
        ("Closed", ago(&row.closed_at)),
        ("Archived", ago(&row.archived_at)),
    ];
    if style.verbose {
        set.push(("Id", Some(row.id.clone())));
        set.push((
            "Holder",
            row.assignee
                .as_ref()
                .map(|h| format!("{}:{}", h.kind, h.id)),
        ));
    }
    let set: Vec<(&str, String)> = set
        .into_iter()
        .filter_map(|(name, value)| value.map(|v| (name, v)))
        .collect();
    let rows: Vec<Vec<String>> = set
        .chunks(2)
        .map(|pair| {
            let mut cells = Vec::new();
            for (i, (name, value)) in pair.iter().enumerate() {
                let indent = if i == 0 { INDENT } else { "" };
                cells.push(format!("{indent}{}", style.dim(name)));
                cells.push(value.clone());
            }
            cells
        })
        .collect();
    style.table(&rows)
}

/// The relations and the work, one line each, the name on the first line of its kind.
fn relations(record: &Record, style: &Style) -> Vec<Vec<String>> {
    let mut rows = Vec::new();
    let mut named = |name: &str, lines: Vec<String>| {
        for (i, line) in lines.into_iter().enumerate() {
            let name = if i == 0 {
                style.dim(name)
            } else {
                String::new()
            };
            rows.push(vec![name, line]);
        }
    };
    let edge = |e: &EdgeRow| format!("{}  {}", style.ticket(&e.key), style.status(&e.status));
    named("Depends on", record.deps.iter().map(edge).collect());
    named("Dependents", record.dependents.iter().map(edge).collect());
    let keys = |keys: &[String]| -> Vec<String> {
        if keys.is_empty() {
            Vec::new()
        } else {
            vec![keys
                .iter()
                .map(|k| style.ticket(k))
                .collect::<Vec<_>>()
                .join(", ")]
        }
    };
    named("Children", keys(&record.children));
    named(
        "Replaced by",
        record.replaced_by.iter().map(|k| style.ticket(k)).collect(),
    );
    named("Replaces", keys(&record.replaces));
    named(
        "Request",
        record
            .row
            .request
            .iter()
            .map(|r| style.ticket(r.key.as_deref().unwrap_or(&r.id)))
            .collect(),
    );
    named("Work", record.work.iter().map(|w| work(w, style)).collect());
    named(
        "References",
        record.references.iter().map(|r| r.line()).collect(),
    );
    rows
}

/// A work link in one line: what it links, then its state dimmed.
fn work(w: &WorkRow, style: &Style) -> String {
    match &w.state {
        Some(state) => format!("{}  {}", link(w), style.dim(state)),
        None => link(w),
    }
}

/// What a work link links: `PR #<n>` for a pull request's URL, else its kind and its URL or
/// branch.
pub(super) fn link(w: &WorkRow) -> String {
    match (w.kind.as_str(), &w.url, &w.branch) {
        ("pr", Some(url), _) => match url.rsplit_once("/pull/") {
            Some((_, n)) if !n.is_empty() && n.bytes().all(|b| b.is_ascii_digit()) => {
                format!("PR #{n}")
            }
            _ => format!("PR {url}"),
        },
        (kind, Some(url), _) => format!("{kind} {url}"),
        (kind, None, Some(branch)) => format!("{kind} {branch}"),
        (kind, None, None) => kind.to_owned(),
    }
}

/// A note in the timeline: when, who, and its text, wrapped under itself.
fn timeline(note: &NoteRow, style: &Style) -> String {
    let when = note
        .created_at
        .as_deref()
        .map_or_else(|| "–".to_owned(), |at| style.ago(at));
    let who = note.created_by.as_deref().unwrap_or("–");
    let who = if style.verbose || who.chars().count() <= SHORT {
        who.to_owned()
    } else {
        who.chars().take(SHORT).collect()
    };
    let lead = format!("{INDENT}{when}{INDENT}{who}{INDENT}");
    let hang = " ".repeat(lead.chars().count());
    let body = wrap(
        note.body.trim(),
        style.width.saturating_sub(hang.len()),
        &hang,
    );
    format!(
        "{INDENT}{}{INDENT}{who}{INDENT}{}",
        style.dim(&when),
        body.strip_prefix(&hang).unwrap_or(&body)
    )
}

/// `text` wrapped at spaces to `width` columns, each line after `indent`; a word longer than the
/// width stands alone on its line, and the text's own line breaks stay.
fn wrap(text: &str, width: usize, indent: &str) -> String {
    let mut out = String::new();
    for paragraph in text.trim_end().lines() {
        let mut line = String::new();
        for word in paragraph.split_whitespace() {
            let wanted = line.chars().count() + 1 + word.chars().count();
            if !line.is_empty() && wanted > width {
                out.push_str(&format!("{indent}{line}\n"));
                line.clear();
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(word);
        }
        if line.is_empty() {
            out.push('\n');
        } else {
            out.push_str(&format!("{indent}{line}\n"));
        }
    }
    out
}

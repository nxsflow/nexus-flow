//! `list`, the lanes, `mentioned-by` and `search` in a terminal (NXS-331, card B1): five aligned
//! columns, key, type, status, priority and title, the title cut to the width; `-v` adds the
//! assignee, the labels and the due date before the title. Below them a footer counts the
//! tickets by status, and a page names the token of the next one.

use super::{Listed, Row};
use crate::output::Style;

/// The statuses in the order the footer counts them; any other follows as it is.
const ORDER: [&str; 5] = ["in_progress", "open", "blocked", "deferred", "closed"];

/// `rows` as the list's screen, or "0 tickets" when there are none.
pub(super) fn screen(listed: &Listed, style: &Style) -> String {
    let (rows, page) = match listed {
        Listed::All(rows) => (rows, None),
        Listed::Page(page) => (&page.items, Some(page)),
    };
    if rows.is_empty() && page.is_none_or(|p| p.total == 0) {
        return format!("{}\n", style.dim("0 tickets"));
    }
    let mut text = table(rows, style);
    let counted = match page {
        Some(page) => format!("{} of {}", rows.len(), tickets(page.total)),
        None => tickets(rows.len()),
    };
    let mut footer = vec![counted];
    footer.extend(counts(rows));
    text.push_str(&style.footer(&footer.join(" · ")));
    if let Some(token) = page
        .and_then(|p| p.paging.as_ref())
        .and_then(|p| p.next_token.as_deref())
    {
        text.push_str(&style.hint("next page", &format!("--token {token}")));
    }
    text
}

/// `rows` under a header, in the columns the list shows.
fn table(rows: &[Row], style: &Style) -> String {
    let mut header = vec!["KEY", "TYPE", "STATUS", "PRI"];
    if style.verbose {
        header.extend(["ASSIGNEE", "LABELS", "DUE"]);
    }
    header.push("TITLE");
    let mut lines = vec![header.iter().map(|h| style.dim(h)).collect::<Vec<_>>()];
    for row in rows {
        let mut line = vec![
            style.ticket(&row.key),
            style.kind(&row.kind),
            style.status(shown(row)),
            style.priority(row.priority),
        ];
        if style.verbose {
            let unset = || style.dim("–");
            line.push(
                row.assignee
                    .as_ref()
                    .map_or_else(unset, |h| h.name().to_owned()),
            );
            line.push(if row.labels.is_empty() {
                unset()
            } else {
                row.labels.join(", ")
            });
            line.push(row.due.clone().unwrap_or_else(unset));
        }
        line.push(row.title.clone());
        lines.push(line);
    }
    style.table(&lines)
}

/// The status a person reads: an open ticket that is blocked or deferred shows as such.
pub(in crate::cmd::ticket) fn shown(row: &Row) -> &str {
    match row.status.as_str() {
        "open" if row.blocked == Some(true) => "blocked",
        "open" if row.deferred == Some(true) => "deferred",
        status => status,
    }
}

/// "1 ticket", or "<n> tickets".
fn tickets(n: usize) -> String {
    if n == 1 {
        "1 ticket".to_owned()
    } else {
        format!("{n} tickets")
    }
}

/// How many of `rows` are in each status, in [`ORDER`], such as "2 open".
fn counts(rows: &[Row]) -> Vec<String> {
    let mut statuses: Vec<&str> = rows.iter().map(shown).collect();
    statuses.sort_by_key(|s| ORDER.iter().position(|o| o == s).unwrap_or(ORDER.len()));
    statuses.dedup();
    statuses
        .into_iter()
        .map(|status| {
            let n = rows.iter().filter(|r| shown(r) == status).count();
            let word = match status {
                "in_progress" => "in progress",
                "closed" => "done",
                other => other,
            };
            format!("{n} {word}")
        })
        .collect()
}

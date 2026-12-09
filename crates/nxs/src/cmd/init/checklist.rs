//! The checklist `nxs init` prints for a person (NXS-332, card B7): one line per part, its mark
//! (`✓` done, `○` open, `!` a warning), its name, what it found, and the next step at the right as
//! a command, the arrows aligned. With `-v` a line lists its files below it. `nxs factory install`
//! and `nxs genesis create` alone print their own lines of it.

use crate::output::Style;

/// A line's mark.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Done,
    Open,
    Warning,
}

/// One line of the checklist.
#[derive(Debug)]
pub struct Row {
    pub mark: Mark,
    pub name: &'static str,
    pub detail: String,
    /// The command that does the next step, printed after `→`.
    pub next: Option<String>,
    /// The files listed below the line with `-v`.
    pub files: Vec<String>,
}

impl Row {
    /// A line with no next step and no files.
    pub fn new(mark: Mark, name: &'static str, detail: impl Into<String>) -> Row {
        Row {
            mark,
            name,
            detail: detail.into(),
            next: None,
            files: Vec::new(),
        }
    }

    /// The line with `next` as its next step.
    pub fn then(mut self, next: impl Into<String>) -> Row {
        self.next = Some(next.into());
        self
    }

    /// The line with `files` listed below it with `-v`.
    pub fn listing(mut self, files: Vec<String>) -> Row {
        self.files = files;
        self
    }
}

/// `rows` as the checklist prints them: the names aligned, and the arrows of the lines with a
/// next step aligned after the widest of their details.
pub fn print(rows: &[Row], style: &Style) -> String {
    let names = rows.iter().map(|r| r.name.len()).max().unwrap_or(0);
    let details = rows
        .iter()
        .filter(|r| r.next.is_some())
        .map(|r| r.detail.chars().count())
        .max()
        .unwrap_or(0);
    let margin = " ".repeat(2 + 2 + names + 2);
    let mut text = String::new();
    for row in rows {
        let mark = match row.mark {
            Mark::Done => style.ok("✓"),
            Mark::Open => "○".to_owned(),
            Mark::Warning => style.caution("!"),
        };
        text.push_str(&format!("  {mark} {:<names$}  {}", row.name, row.detail));
        if let Some(next) = &row.next {
            let pad = details - row.detail.chars().count();
            text.push_str(&format!("{}  {} {next}", " ".repeat(pad), style.dim("→")));
        }
        text.push('\n');
        if style.verbose {
            for file in &row.files {
                text.push_str(&format!("{margin}{}\n", style.dim(file)));
            }
        }
    }
    text
}

/// The line of the CODEOWNERS check for `scope`: a warning without a CODEOWNERS file, done when
/// `codeowners` gives every path a code owner, and otherwise a warning that counts the paths
/// without one and lists them with `-v`.
pub fn codeowners(codeowners: Option<(&str, Vec<String>)>, scope: &str) -> Row {
    const NAME: &str = "CODEOWNERS";
    match codeowners {
        None => Row::new(
            Mark::Warning,
            NAME,
            format!("none — no owner reviews changes to {scope}"),
        ),
        Some((file, uncovered)) if uncovered.is_empty() => {
            Row::new(Mark::Done, NAME, format!("{file} covers {scope}"))
        }
        Some((file, uncovered)) => Row::new(
            Mark::Warning,
            NAME,
            format!("{} without a code owner", count(uncovered.len(), "path")),
        )
        .then(format!("add rules to {file}"))
        .listing(uncovered),
    }
}

/// `n` and `noun`, plural unless `n` is 1: "1 file", "9 files".
pub fn count(n: usize, noun: &str) -> String {
    if n == 1 {
        format!("1 {noun}")
    } else {
        format!("{n} {noun}s")
    }
}

/// The line of a report whose files `written` were written: their count and `next`, or
/// "nothing written".
pub fn written(name: &'static str, written: Vec<String>, next: &str) -> Row {
    if written.is_empty() {
        return Row::new(Mark::Done, name, "nothing written");
    }
    Row::new(
        Mark::Done,
        name,
        format!("{} written", count(written.len(), "file")),
    )
    .then(next)
    .listing(written)
}

/// `id` shortened to its first `head` and last `tail` characters around `…`, or whole with `-v`.
pub fn short(id: &str, head: usize, tail: usize, style: &Style) -> String {
    if style.verbose || id.len() <= head + tail + 1 {
        return id.to_owned();
    }
    format!("{}…{}", &id[..head], &id[id.len() - tail..])
}

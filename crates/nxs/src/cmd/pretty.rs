//! What the screens of sync, members, requests and the other commands share (NXS-333): ids
//! shortened as a person reads them, a record's fields aligned, and counts in words.

use std::fmt::Display;

use crate::output::Style;

/// A member's or an object's id as the pretty view shows it: its first four characters, `…` and
/// its last two, such as `a91f…02`; in full with `-v`, or when it is no longer than that.
pub fn short(style: &Style, id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if style.verbose || chars.len() <= 7 {
        return id.to_owned();
    }
    let head: String = chars[..4].iter().collect();
    let tail: String = chars[chars.len() - 2..].iter().collect();
    format!("{head}…{tail}")
}

/// A space's id as the pretty view shows it: its first four characters and `…`, such as `9c1e…`;
/// in full with `-v`.
pub fn space(style: &Style, id: &str) -> String {
    let chars: Vec<char> = id.chars().collect();
    if style.verbose || chars.len() <= 5 {
        return id.to_owned();
    }
    let head: String = chars[..4].iter().collect();
    format!("{head}…")
}

/// A record's fields, one a line, indented by two spaces, the values aligned after the widest
/// name. A value is cut to the terminal's width, so never pass a code a person copies.
pub fn fields(style: &Style, fields: &[(&str, String)]) -> String {
    let rows: Vec<Vec<String>> = fields
        .iter()
        .map(|(name, value)| vec![format!("  {name}"), value.clone()])
        .collect();
    style.table(&rows)
}

/// `count` and `one` or `many` after it: "1 change", "2 changes". The screens and the `--md`
/// lines both count with it.
pub fn count<N: Display + PartialEq + From<u8>>(count: N, one: &str, many: &str) -> String {
    if count == N::from(1) {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// `text`, which another member wrote, as a terminal may print it (NXS-700): each control
/// character but the tab, and each character that reorders the text around it, written as its
/// escape, such as `\u{1b}`, so the text cannot move the cursor, clear the screen or hide itself.
pub fn printable(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c != '\t' && (c.is_control() || reorders(c)) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
    }
    out
}

/// Whether `c` is one of Unicode's bidirectional controls, which reorder what a terminal shows.
fn reorders(c: char) -> bool {
    matches!(c, '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}')
}

/// A unified `diff` as a screen shows it (NXS-700): each line indented by `indent`, without
/// fences, with its `+`, `-` or space kept so it reads without colour too; added lines green,
/// removed lines red, hunk headers and the missing-newline marker dimmed. Its text is passed
/// through [`printable`].
pub fn diff(style: &Style, diff: &str, indent: &str) -> String {
    let mut out = String::new();
    for line in diff.lines() {
        let line = printable(line);
        let shown = if line.starts_with("@@") || line.starts_with('\\') {
            style.dim(&line)
        } else if line.starts_with('+') {
            style.ok(&line)
        } else if line.starts_with('-') {
            style.failed(&line)
        } else {
            line
        };
        out.push_str(format!("{indent}{shown}").trim_end());
        out.push('\n');
    }
    out
}

//! What the screens of sync, members, requests and the other commands share (NXS-333): ids
//! shortened as a person reads them, a record's fields aligned, and counts in words.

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

/// `count` and `one` or `many` after it: "1 change", "2 changes".
pub fn count(count: u64, one: &str, many: &str) -> String {
    if count == 1 {
        format!("1 {one}")
    } else {
        format!("{count} {many}")
    }
}

/// The colours the command screens use besides [`Style`]'s own helpers: green for done, yellow
/// for waiting, red for refused, and a title in bold and underlined. Plain text when colour is
/// off.
pub trait Paint {
    fn green(&self, text: &str) -> String;
    fn yellow(&self, text: &str) -> String;
    fn red(&self, text: &str) -> String;
    fn title(&self, text: &str) -> String;
}

impl Paint for Style {
    fn green(&self, text: &str) -> String {
        paint(self, "32", text)
    }

    fn yellow(&self, text: &str) -> String {
        paint(self, "33", text)
    }

    fn red(&self, text: &str) -> String {
        paint(self, "31", text)
    }

    fn title(&self, text: &str) -> String {
        paint(self, "1;4", text)
    }
}

/// `text` with the ANSI attribute `code`, when colour is on.
fn paint(style: &Style, code: &str, text: &str) -> String {
    if style.color {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_owned()
    }
}

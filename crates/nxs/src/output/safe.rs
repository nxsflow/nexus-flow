//! What the pretty format lets reach a terminal (NXS-709). Text from a space is written by other
//! members, so everything the pretty format prints passes through [`terminal_safe`]: it keeps the
//! line breaks, the tabs and the colour codes [`Style`](super::Style) writes, prints a Windows
//! line ending as a line break, and writes every other control character and each character that
//! reorders the text around it as its escape, such as `\u{1b}`. A screen needs to do nothing for
//! it: [`Format::render`](super::Format) and the errors and warnings pass their text through it,
//! and so does the outcome of every command printed in the pretty format.

/// The SGR parameters [`Style`](super::Style) writes: reset, bold, dim, red, green, yellow,
/// magenta, cyan, and bold with underline.
const STYLE_CODES: &[&str] = &["0", "1", "2", "31", "32", "33", "35", "36", "1;4"];

/// `text` as a terminal may print it: [`Style`](super::Style)'s colour codes, line breaks and tabs
/// as they are, a Windows line ending as a line break, and each other character [`escaped`]
/// names as its escape.
pub fn terminal_safe(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(c) = rest.chars().next() {
        if let Some(len) = style_code(rest) {
            out.push_str(&rest[..len]);
            rest = &rest[len..];
            continue;
        }
        if let Some(after) = rest.strip_prefix("\r\n") {
            out.push('\n');
            rest = after;
            continue;
        }
        if c != '\n' && c != '\t' && escaped(c) {
            out.extend(c.escape_unicode());
        } else {
            out.push(c);
        }
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// The length of the colour code `text` starts with, when it is one [`Style`](super::Style)
/// writes.
fn style_code(text: &str) -> Option<usize> {
    let body = text.strip_prefix("\x1b[")?;
    STYLE_CODES
        .iter()
        .find(|code| {
            body.strip_prefix(**code)
                .is_some_and(|rest| rest.starts_with('m'))
        })
        .map(|code| "\x1b[".len() + code.len() + 1)
}

/// Whether a terminal must not get `c` as it is: a control character, such as the escape that
/// starts a sequence, a bell or a carriage return, or a character that reorders the text around
/// it. The line break and the tab are control characters too; a caller that keeps them says so.
pub fn escaped(c: char) -> bool {
    c.is_control() || reorders(c)
}

/// Whether `c` is one of Unicode's bidirectional controls: the marks, the embeddings and
/// overrides, the isolates and the Arabic letter mark.
fn reorders(c: char) -> bool {
    matches!(
        c,
        '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
    )
}

#[cfg(test)]
mod tests;

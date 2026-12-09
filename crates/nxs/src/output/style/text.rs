//! Text that fits the terminal (NXS-330): its width counts only what shows, not the ANSI codes
//! around it; a cut text ends in `…` and closes its colour; a table aligns its columns and cuts
//! only its last one, so a key in an earlier column is never cut.

use super::Style;

/// The code that ends every ANSI attribute.
const RESET: &str = "\x1b[0m";
/// The two spaces between a table's columns.
const GAP: &str = "  ";

impl Style {
    /// `text` cut to `width` columns, its last one `…`, when it is wider; the ANSI codes in it
    /// count for nothing and stay, and a colour the cut leaves open is closed.
    pub fn truncate(&self, text: &str, width: usize) -> String {
        if visible_width(text) <= width {
            return text.to_owned();
        }
        let mut cut = String::new();
        let mut shown = 0;
        let mut chars = text.chars();
        while let Some(c) = chars.next() {
            if c == '\x1b' {
                cut.push(c);
                for c in chars.by_ref() {
                    cut.push(c);
                    if c.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else if shown + 1 < width {
                cut.push(c);
                shown += 1;
            } else {
                break;
            }
        }
        if width > 0 {
            cut.push('…');
        }
        if cut.contains('\x1b') && !cut.ends_with(RESET) {
            cut.push_str(RESET);
        }
        cut
    }

    /// `rows` as a table: each column as wide as its widest cell, two spaces apart, and the last
    /// column cut to what the terminal's width leaves of it. Put a row's title last.
    pub fn table(&self, rows: &[Vec<String>]) -> String {
        let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
        let widths: Vec<usize> = (0..columns.saturating_sub(1))
            .map(|i| {
                rows.iter()
                    .filter_map(|row| row.get(i))
                    .map(|cell| visible_width(cell))
                    .max()
                    .unwrap_or(0)
            })
            .collect();
        let mut table = String::new();
        for row in rows {
            let mut line = String::new();
            for (i, cell) in row.iter().enumerate() {
                match widths.get(i) {
                    Some(&width) if i + 1 < row.len() => {
                        line.push_str(cell);
                        line.push_str(&" ".repeat(width - visible_width(cell)));
                        line.push_str(GAP);
                    }
                    _ => {
                        let room = self.width.saturating_sub(visible_width(&line));
                        line.push_str(&self.truncate(cell, room));
                    }
                }
            }
            table.push_str(&line);
            table.push('\n');
        }
        table
    }
}

/// The columns `text` takes in a terminal: its characters outside ANSI codes.
pub fn visible_width(text: &str) -> usize {
    let mut width = 0;
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c == '\x1b' {
            chars.by_ref().find(char::is_ascii_alphabetic);
        } else {
            width += 1;
        }
    }
    width
}

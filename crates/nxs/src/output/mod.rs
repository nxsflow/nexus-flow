//! The output contract (RFC 0001, "Reading and writing"): JSON when stdout is not a terminal or
//! with `--json`, one compact line, with the fields in the order the record declares them;
//! Markdown with `--md`. Neither holds a time, a path or anything else that is not in the local
//! copy, so the same copy gives the same bytes. With stdout a terminal and neither flag, the
//! pretty format prints a screen for a person (NXS-330), in the look [`Style`] gives, with text
//! from the space's control characters escaped by [`terminal_safe`] (NXS-709).

use serde::Serialize;

mod safe;
mod style;

pub use safe::{escaped, terminal_safe};
pub use style::{Style, Zone};

/// How a command's result is printed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Json,
    Md,
    Pretty(Style),
}

/// A command's result, printable in every format.
pub trait Render: Serialize {
    /// The result as Markdown, ending in a newline.
    fn markdown(&self) -> String;

    /// The result as a screen for a person in a terminal, ending in a newline. A command that
    /// has no screen of its own prints its Markdown.
    fn pretty(&self, _style: &Style) -> String {
        self.markdown()
    }
}

impl Format {
    /// `record` as this format prints it.
    pub fn render<R: Render>(self, record: &R) -> String {
        match self {
            Format::Json => {
                let mut line = serde_json::to_string(record).expect("a record serializes to JSON");
                line.push('\n');
                line
            }
            Format::Md => record.markdown(),
            Format::Pretty(style) => terminal_safe(&record.pretty(&style)),
        }
    }

    /// The warning `text` as stderr prints it: `warning: <text>`, or a yellow `! <text>` in the
    /// pretty format.
    pub fn warning(self, text: &str) -> String {
        match self {
            Format::Pretty(style) => terminal_safe(&style.warning(text)),
            Format::Json | Format::Md => format!("warning: {text}\n"),
        }
    }
}

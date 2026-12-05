//! How the pretty format looks (NXS-330): colour on or off, the terminal's width, whether `-v`
//! asks for the fields the pretty view hides, and the instant the screen is printed at. The
//! command modules build their screens from its helpers, so every screen looks alike.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::Terminal;

/// The ANSI codes the pretty format uses.
const RESET: &str = "0";
const BOLD: &str = "1";
const DIM: &str = "2";
const RED: &str = "31";
const GREEN: &str = "32";
const YELLOW: &str = "33";
const MAGENTA: &str = "35";
const CYAN: &str = "36";

/// The look of the pretty format.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Style {
    /// Colour and other ANSI attributes are printed.
    pub color: bool,
    /// The terminal's width in columns.
    pub width: usize,
    /// `-v` asks for the fields the pretty view hides: object ids, account fields, file lists.
    pub verbose: bool,
    /// Now, in seconds after the epoch, which relative times count from.
    pub now: i64,
}

impl Style {
    /// The style of `terminal`, at the present instant.
    pub fn new(terminal: Terminal, verbose: bool) -> Style {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX));
        Style {
            color: terminal.color,
            width: terminal.width,
            verbose,
            now,
        }
    }

    /// `text` with the ANSI attribute `code`, when colour is on.
    fn paint(&self, code: &str, text: &str) -> String {
        if self.color {
            format!("\x1b[{code}m{text}\x1b[{RESET}m")
        } else {
            text.to_owned()
        }
    }

    /// `text` dimmed: what a person reads second.
    pub fn dim(&self, text: &str) -> String {
        self.paint(DIM, text)
    }

    /// An error as stderr prints it: a red `✗ <what failed>`, the dimmed hint when there is one,
    /// and the dimmed `[<code>]`. The hint is the "run …" a message ends in after `; `.
    pub fn error(&self, code: &str, msg: &str) -> String {
        let mut text = self.paint(RED, &format!("✗ {}", failure(msg).0));
        text.push('\n');
        if let Some(hint) = failure(msg).1 {
            text.push_str(&format!("  {}\n", self.dim(&hint)));
        }
        text.push_str(&format!("  {}\n", self.dim(&format!("[{code}]"))));
        text
    }

    /// A warning as stderr prints it: a yellow `! <text>`.
    pub fn warning(&self, text: &str) -> String {
        format!("{}\n", self.paint(YELLOW, &format!("! {text}")))
    }
}

/// `msg` split into what failed and what to do, where it has the form "…; run X".
fn failure(msg: &str) -> (&str, Option<String>) {
    match msg.rsplit_once("; run ") {
        Some((what, run)) => (what, Some(format!("run {run}"))),
        None => (msg, None),
    }
}

#[cfg(test)]
mod tests;

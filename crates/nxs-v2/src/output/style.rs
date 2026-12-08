//! How the pretty format looks (NXS-330): colour on or off, the terminal's width, whether `-v`
//! asks for the fields the pretty view hides, and the instant the screen is printed at. The
//! command modules build their screens from its helpers, so every screen looks alike.

use std::time::{SystemTime, UNIX_EPOCH};

use crate::Terminal;

mod text;
mod time;

pub use time::Zone;

/// The ANSI codes the pretty format uses.
const RESET: &str = "0";
const BOLD: &str = "1";
const DIM: &str = "2";
const RED: &str = "31";
const GREEN: &str = "32";
const YELLOW: &str = "33";
const MAGENTA: &str = "35";
const CYAN: &str = "36";
const BOLD_UNDERLINE: &str = "1;4";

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

    /// `text` in green: what went well, such as `✓ Recorded` or "in force".
    pub fn ok(&self, text: &str) -> String {
        self.paint(GREEN, text)
    }

    /// `text` in red: what failed inside a screen, where [`Style::error`]'s three stderr lines
    /// do not fit.
    pub fn failed(&self, text: &str) -> String {
        self.paint(RED, text)
    }

    /// `text` in yellow: a caution inside a screen, such as a `!` line, where
    /// [`Style::warning`]'s whole stderr line does not fit.
    pub fn caution(&self, text: &str) -> String {
        self.paint(YELLOW, text)
    }

    /// A ticket's key in a list, in cyan.
    pub fn ticket(&self, key: &str) -> String {
        self.paint(CYAN, key)
    }

    /// A screen's title, bold and underlined.
    pub fn title(&self, text: &str) -> String {
        self.paint(BOLD_UNDERLINE, text)
    }

    /// A key, such as a ticket's `NXS-330`, in bold.
    pub fn key(&self, key: &str) -> String {
        self.paint(BOLD, key)
    }

    /// A ticket's type in its colour: bug red, feature and epic magenta, chore and question
    /// cyan, any other plain.
    pub fn kind(&self, kind: &str) -> String {
        match kind {
            "bug" => self.paint(RED, kind),
            "feature" | "epic" => self.paint(MAGENTA, kind),
            "chore" | "question" => self.paint(CYAN, kind),
            _ => kind.to_owned(),
        }
    }

    /// A ticket's status with its sign and colour: `○ open`, a yellow `● in progress`, a green
    /// `✓ done` for `closed`, a red `✗ blocked` and a dim `◌ deferred`; any other as it is.
    pub fn status(&self, status: &str) -> String {
        match status {
            "open" => "○ open".to_owned(),
            "in_progress" => self.paint(YELLOW, "● in progress"),
            "closed" => self.paint(GREEN, "✓ done"),
            "blocked" => self.paint(RED, "✗ blocked"),
            "deferred" => self.dim("◌ deferred"),
            _ => status.to_owned(),
        }
    }

    /// A priority: a red `P0`, a yellow `P1`, `P2` to `P4` plain, and none a dim `–`.
    pub fn priority(&self, priority: Option<i64>) -> String {
        match priority {
            Some(0) => self.paint(RED, "P0"),
            Some(1) => self.paint(YELLOW, "P1"),
            Some(p) => format!("P{p}"),
            None => self.dim("–"),
        }
    }

    /// A footer: a blank line, then `text` dimmed on a line of its own.
    pub fn footer(&self, text: &str) -> String {
        format!("\n{}\n", self.dim(text))
    }

    /// A hint line: what to do, dimmed, then the command that does it, such as
    /// "take one: nxs ticket claim NXS-323".
    pub fn hint(&self, what: &str, command: &str) -> String {
        format!("{} {command}\n", self.dim(&format!("{what}:")))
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

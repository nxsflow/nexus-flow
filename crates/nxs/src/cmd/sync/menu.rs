//! The menu of endpoints `nxs sync` shows when nothing is set up (RFC 0012, "Which endpoints a
//! build offers"), as a seam that needs no terminal: [`keys`] reads the bytes a terminal sends in
//! raw mode, and [`Menu::press`] turns each key into a [`Step`]. Every entry is shown on every
//! build; one the build does not offer is greyed, and Enter on it says why and keeps the menu.

use crate::output::Style;

/// A key the person pressed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Enter,
    Esc,
    /// Ctrl-C or Ctrl-D, which a terminal in raw mode sends as bytes.
    Interrupt,
    Char(char),
}

/// What a key did to the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    Moved,
    /// Enter on an entry the build does not offer: the menu stays and says why.
    Explained(String),
    /// Enter on a stage the build offers.
    Chosen(String),
    /// Esc or Ctrl-C: nothing is written.
    Cancelled,
    Ignored,
}

/// The escape byte, which starts Esc and every escape sequence.
const ESC: u8 = 0x1b;

/// The keys in `bytes`, as a terminal in raw mode sends them: the arrows as `ESC [ A` or
/// `ESC O A`, Enter as CR or LF (CR LF once), Ctrl-C and Ctrl-D as their bytes, and an Esc that
/// starts no sequence as Esc. A sequence the menu does not use is read whole and dropped.
pub fn keys(bytes: &[u8]) -> Vec<Key> {
    let mut keys = Vec::new();
    let mut i = 0;
    while i < bytes.len() {
        match bytes[i] {
            ESC if matches!(bytes.get(i + 1), Some(b'[' | b'O')) && i + 2 < bytes.len() => {
                // Parameter and intermediate bytes, then one final byte (ECMA-48, 5.4).
                let mut end = i + 2;
                while end < bytes.len() && (0x20..0x40).contains(&bytes[end]) {
                    end += 1;
                }
                match bytes.get(end) {
                    Some(b'A') => keys.push(Key::Up),
                    Some(b'B') => keys.push(Key::Down),
                    _ => {}
                }
                i = end + 1;
            }
            ESC => {
                keys.push(Key::Esc);
                i += 1;
            }
            b'\r' if bytes.get(i + 1) == Some(&b'\n') => {
                keys.push(Key::Enter);
                i += 2;
            }
            b'\r' | b'\n' => {
                keys.push(Key::Enter);
                i += 1;
            }
            0x03 | 0x04 => {
                keys.push(Key::Interrupt);
                i += 1;
            }
            byte => {
                if byte.is_ascii_graphic() {
                    keys.push(Key::Char(char::from(byte)));
                }
                i += 1;
            }
        }
    }
    keys
}

/// One entry of the menu.
struct Entry {
    /// The stage it takes; `None` for "Your own URL", which no build offers yet.
    stage: Option<&'static str>,
    /// What the menu shows.
    shown: &'static str,
    /// The builds that offer it, which a greyed entry names.
    builds: &'static str,
    /// The endpoint, as the line once chosen and a greyed entry's reason name it.
    through: &'static str,
}

/// The entries, in the menu's order.
const ENTRIES: [Entry; 3] = [
    Entry {
        stage: Some("staging"),
        shown: "staging.manufakt.io",
        builds: "alpha and beta builds",
        through: "staging",
    },
    Entry {
        stage: Some("prod"),
        shown: "manufakt.io",
        builds: "stable builds",
        through: "manufakt.io",
    },
    Entry {
        stage: None,
        shown: "Your own URL",
        builds: "not supported yet",
        through: "",
    },
];

/// What Enter on "Your own URL" says.
pub const OWN_URL: &str =
    "Not supported in this flow yet. `nxs sync --relay <url>` sets a relay without sign-in.";

/// The line under the entries.
const HELP: &str = "\u{2191}\u{2193} to move, Enter to choose, Esc to cancel";

/// The menu: its entries and the selected one.
#[derive(Debug)]
pub struct Menu {
    offered: Vec<String>,
    selected: usize,
}

impl Menu {
    /// The menu of a build that offers `offered`, with `named` preselected when offered, else the
    /// first stage offered; `None` when the build offers no stage.
    pub fn new(offered: Vec<String>, named: Option<&str>) -> Option<Menu> {
        let place = |stage: &str| ENTRIES.iter().position(|e| e.stage == Some(stage));
        let selected = named
            .filter(|named| offered.iter().any(|o| o == named))
            .and_then(place)
            .or_else(|| offered.iter().find_map(|o| place(o)))?;
        Some(Menu { offered, selected })
    }

    /// The selected entry's place in the menu.
    #[cfg(test)]
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// What `key` does.
    pub fn press(&mut self, key: Key) -> Step {
        match key {
            Key::Up if self.selected > 0 => {
                self.selected -= 1;
                Step::Moved
            }
            Key::Down if self.selected + 1 < ENTRIES.len() => {
                self.selected += 1;
                Step::Moved
            }
            Key::Enter => self.enter(),
            Key::Esc | Key::Interrupt => Step::Cancelled,
            _ => Step::Ignored,
        }
    }

    /// Enter on the selected entry.
    fn enter(&self) -> Step {
        let entry = &ENTRIES[self.selected];
        match entry.stage {
            Some(stage) if self.offers(stage) => Step::Chosen(stage.to_owned()),
            Some(_) => {
                let through = ENTRIES
                    .iter()
                    .find(|e| e.stage.is_some_and(|s| self.offers(s)))
                    .map_or("", |e| e.through);
                Step::Explained(format!(
                    "{} comes with {}. This build syncs through {through}.",
                    entry.shown, entry.builds
                ))
            }
            None => Step::Explained(OWN_URL.to_owned()),
        }
    }

    /// Whether the build offers `stage`.
    fn offers(&self, stage: &str) -> bool {
        self.offered.iter().any(|o| o == stage)
    }

    /// The menu's lines in `style`, with what it `said` last: the question, the entries with a
    /// mark at the selected one and the greyed ones dim, and the keys to press.
    pub fn screen(&self, style: &Style, said: Option<&str>) -> Vec<String> {
        let mut lines = vec![
            "Where should this repository sync?".to_owned(),
            String::new(),
        ];
        for (n, entry) in ENTRIES.iter().enumerate() {
            let mark = match n == self.selected {
                true => '\u{276f}',
                false => ' ',
            };
            match entry.stage.is_some_and(|s| self.offers(s)) {
                true => lines.push(format!("{mark} {}", entry.shown)),
                false => {
                    lines.push(style.dim(&format!("{mark} {} ({})", entry.shown, entry.builds)))
                }
            }
        }
        lines.push(String::new());
        lines.extend(said.map(str::to_owned));
        lines.push(style.dim(HELP));
        lines
    }

    /// The endpoint `stage` names, as the line once chosen shows it.
    pub fn endpoint(stage: &str) -> String {
        match stage {
            "prod" => "manufakt.io".to_owned(),
            other => format!("manufakt.io {other}"),
        }
    }
}

#[cfg(test)]
mod tests;

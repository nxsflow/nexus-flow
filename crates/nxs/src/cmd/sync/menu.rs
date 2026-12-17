//! The menu of endpoints `nxs sync` shows when nothing is set up (RFC 0012, "Which endpoints a
//! build offers"), as a seam that needs no terminal: [`keys`] reads the bytes a terminal sends in
//! raw mode, and [`Menu::press`] turns each key into a [`Step`].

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

/// The keys in `bytes`.
pub fn keys(bytes: &[u8]) -> Vec<Key> {
    let _ = bytes;
    todo!()
}

/// The menu: its entries and the selected one.
#[derive(Debug)]
pub struct Menu {
    offered: Vec<String>,
    selected: usize,
}

impl Menu {
    /// The menu of a build that offers `offered`, with `named` preselected when offered; `None`
    /// when the build offers no stage.
    pub fn new(offered: Vec<String>, named: Option<&str>) -> Option<Menu> {
        let _ = (offered, named);
        todo!()
    }

    /// The selected entry's place in the menu.
    pub fn selected(&self) -> usize {
        todo!()
    }

    /// What `key` does.
    pub fn press(&mut self, key: Key) -> Step {
        let _ = key;
        todo!()
    }

    /// The menu's lines in `style`, with what it `said` last.
    pub fn screen(&self, style: &Style, said: Option<&str>) -> Vec<String> {
        let _ = (style, said, &self.offered, self.selected);
        todo!()
    }
}

#[cfg(test)]
mod tests;

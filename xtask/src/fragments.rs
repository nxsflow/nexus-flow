//! Change fragments (`changes/<slug>.md`), English only (NXS-357; decision "fragments and release
//! notes are English only", NXS-350).

use anyhow::{bail, Result};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Breaking,
    Feature,
    Fix,
    Deprecation,
    Security,
    Internal,
}

impl Kind {
    pub fn parse(_s: &str) -> Result<Self> {
        bail!("not yet")
    }
    pub fn as_str(self) -> &'static str {
        ""
    }
    pub fn required_sections(self) -> &'static [Section] {
        &[]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Problem,
    Use,
    Migration,
    Symptom,
    When,
    Cause,
    Fix,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Introduced {
    Cycle,
    Version(String),
}

impl Introduced {
    pub fn parse(_s: &str) -> Result<Self> {
        bail!("not yet")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facade {
    None,
    Changed,
    Breaking,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fragment {
    pub kind: Kind,
    pub tickets: Vec<String>,
    pub introduced: Option<Introduced>,
    pub facade: Option<Facade>,
    pub summary: String,
    pub sections: Vec<(Section, String)>,
}

impl Fragment {
    pub fn section(&self, _s: Section) -> Option<&str> {
        None
    }
}

pub fn parse(_text: &str) -> Result<Fragment> {
    bail!("not yet")
}

#[cfg(test)]
#[path = "fragments_tests.rs"]
mod tests;

//! `cargo xtask cut X.Y.Z` (NXS-360): cut a release branch.

use std::path::Path;

use anyhow::{bail, Result};

/// What [`cut`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    pub version: String,
    pub from: Option<String>,
    pub push: bool,
    pub remote: String,
    pub role: String,
}

/// What [`cut`] did.
#[derive(Clone, Debug)]
pub struct Done {
    pub branch: String,
    pub start: String,
    pub created: bool,
    pub committed: bool,
    pub next_steps: String,
}

pub fn cut(_root: &Path, _opts: &Opts) -> Result<Done> {
    bail!("cut is not built yet")
}

#[cfg(test)]
#[path = "cut_tests.rs"]
mod tests;

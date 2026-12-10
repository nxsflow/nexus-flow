//! `cargo xtask commit-back` (NXS-360): what a published beta or stable writes back to `main`.

use std::path::Path;

use anyhow::{bail, Result};

/// What [`commit_back`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    pub tag: String,
    pub date: String,
    pub main: String,
}

pub fn commit_back(_root: &Path, _opts: &Opts) -> Result<Vec<String>> {
    bail!("commit-back is not built yet")
}

#[cfg(test)]
#[path = "commit_back_tests.rs"]
mod tests;

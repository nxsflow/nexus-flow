//! The `changes` check (NXS-357).

use std::path::Path;

use anyhow::{bail, Result};

pub const SKIP_LABEL: &str = "";

pub fn check(_root: &Path, _base: &str, _labels: &[String]) -> Result<()> {
    bail!("not yet")
}

pub fn validate(_root: &Path) -> Result<usize> {
    bail!("not yet")
}

fn has_no_product_impact(_path: &str) -> bool {
    false
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;

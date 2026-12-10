//! `cargo xtask promotion-check X.Y.Z` (NXS-360): the promotion conditions of a stable.

use std::path::Path;

use anyhow::{bail, Result};

/// What [`check`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    pub version: String,
    pub now: String,
    pub remote: String,
    pub gh: String,
    pub audit: Option<String>,
    pub overrides: Vec<String>,
}

/// The report.
#[derive(Clone, Debug)]
pub struct Report {
    pub header: String,
    pub table: String,
    pub failed: Vec<u8>,
}

pub fn check(_root: &Path, _opts: &Opts) -> Result<Report> {
    bail!("promotion-check is not built yet")
}

pub fn unix_seconds(_s: &str) -> Option<i64> {
    None
}

#[cfg(test)]
#[path = "promotion_check_tests.rs"]
mod tests;

//! `cargo xtask verify-tag` (NXS-360): whether a pushed beta or stable tag may be published.

use std::path::Path;

use anyhow::{bail, Result};
use serde::Serialize;

/// What [`verify`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    pub tag: String,
    pub commit: String,
    pub remote: String,
}

/// The answer, printed as JSON with `--json`.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Verified {
    pub stage: String,
    pub version: String,
    pub last_beta: Option<String>,
}

/// Check that `opts.tag` on `opts.commit` may be published.
pub fn verify(_root: &Path, _opts: &Opts) -> Result<Verified> {
    bail!("verify-tag is not built yet")
}

#[cfg(test)]
#[path = "verify_tag_tests.rs"]
mod tests;

//! `cargo xtask draft-notes X.Y.Z [--stable]` (NXS-359): the curated release notes of a version,
//! `release-notes/X.Y.Z.md`, one file from its first beta to its stable.

use std::path::{Path, PathBuf};

use anyhow::{bail, Result};

/// The arguments of `cargo xtask draft-notes`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// The version whose notes to draft, `X.Y.Z`.
    pub version: String,
    /// Draft for the stable release of the version instead of its next beta.
    #[arg(long)]
    pub stable: bool,
    /// The commit whose fragments, index and tags are read.
    #[arg(long, default_value = "HEAD")]
    pub head: String,
    /// The directory of the notes and of `index.json`, relative to the repository root.
    #[arg(long, default_value = "release-notes")]
    pub dir: String,
}

/// What [`draft`] wrote.
#[derive(Debug)]
pub struct Drafted {
    /// The notes file, relative to the repository root.
    pub path: PathBuf,
    /// One line for the person who ran it.
    pub summary: String,
}

/// Draft the notes of `args.version` in the repository at `root`.
pub fn draft(_root: &Path, _args: &Args) -> Result<Drafted> {
    bail!("not built yet")
}

#[cfg(test)]
#[path = "draft_notes_tests.rs"]
mod tests;

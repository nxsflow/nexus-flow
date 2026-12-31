//! `nxs factory copies [--refresh [--ignore-files] | --check]` (RFC 0013, "How a role session
//! reads its rules", "Commands and the seam"; NXS-639): pm lists the copies of the rules in its
//! sessions' ad-hoc spaces, writes the copies a changed text needs, or checks every copy against
//! the factory space's text at its version, through the seam's `engine.factory_copies`. `--check`
//! fails with `factory_copies_differ` when a copy differs, naming each.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, FactoryCopies, FactoryCopiesMode, FactoryCopy, FactoryCopyDifference, Options,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::output::Render;

/// The flags of `nxs factory copies`.
#[derive(Debug, Args)]
pub struct CopiesArgs {
    /// Write a new copy of each text whose newest copy is not the factory space's version.
    #[arg(long, conflicts_with = "check")]
    refresh: bool,
    /// With --refresh: copy the space's texts even while the checkout's factory/ folder differs.
    #[arg(long, requires = "refresh")]
    ignore_files: bool,
    /// Compare every copy with the factory space's text at its version; fail when one differs.
    #[arg(long)]
    check: bool,
}

/// What `nxs factory copies` prints.
#[derive(Debug, Serialize)]
#[serde(untagged)]
pub enum Copies {
    /// The newest copy of each text, by space and target.
    Listed { copies: Vec<Copy> },
    /// The copies written.
    Refreshed { written: Vec<Copy> },
    /// How many copies were compared; none differs.
    Checked {
        checked: usize,
        differences: Vec<Difference>,
    },
}

/// One copy of a text in one session's space.
#[derive(Debug, Serialize)]
pub struct Copy {
    space: String,
    role: String,
    target: String,
    version: String,
    copied_at: String,
}

#[derive(Debug, Serialize)]
pub struct Difference {
    space: String,
    role: String,
    target: String,
    version: String,
    reason: &'static str,
}

/// Runs `nxs factory copies` with `args`.
pub fn copies(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: CopiesArgs,
) -> Result<Copies, CliError> {
    let mode = match (args.refresh, args.check) {
        (true, _) => FactoryCopiesMode::Refresh {
            ignore_files: args.ignore_files,
        },
        (_, true) => FactoryCopiesMode::Check,
        _ => FactoryCopiesMode::List,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let report = block_on(engine.factory_copies(mode))?;
    Ok(match report {
        FactoryCopies::Listed(copies) => Copies::Listed {
            copies: copies.into_iter().map(Copy::from).collect(),
        },
        FactoryCopies::Refreshed(written) => Copies::Refreshed {
            written: written.into_iter().map(Copy::from).collect(),
        },
        FactoryCopies::Checked {
            checked,
            differences,
        } if differences.is_empty() => Copies::Checked {
            checked,
            differences: Vec::new(),
        },
        FactoryCopies::Checked { differences, .. } => return Err(differ(&differences)),
    })
}

/// `factory_copies_differ`, naming each copy that differs.
fn differ(differences: &[FactoryCopyDifference]) -> CliError {
    let each: Vec<String> = differences
        .iter()
        .map(|d| {
            format!(
                "{} of the {} session in {} at version {} ({})",
                d.target, d.role, d.space, d.version, d.reason
            )
        })
        .collect();
    CliError {
        kind: Kind::Factory("factory_copies_differ"),
        msg: format!(
            "{} differ from the factory space: {}; run nxs factory copies --refresh to write them again",
            match differences.len() {
                1 => "1 copy does".to_owned(),
                n => format!("{n} copies"),
            },
            each.join("; ")
        ),
    }
}

impl From<FactoryCopy> for Copy {
    fn from(c: FactoryCopy) -> Self {
        Copy {
            space: c.space.to_string(),
            role: c.role,
            target: c.target,
            version: c.version,
            copied_at: c.copied_at,
        }
    }
}

impl From<&FactoryCopyDifference> for Difference {
    fn from(d: &FactoryCopyDifference) -> Self {
        Difference {
            space: d.space.to_string(),
            role: d.role.clone(),
            target: d.target.clone(),
            version: d.version.clone(),
            reason: d.reason,
        }
    }
}

/// One row of the Markdown table of copies.
fn row(c: &Copy) -> String {
    format!(
        "| {} | {} | {} | {} | {} |\n",
        c.role, c.target, c.version, c.copied_at, c.space
    )
}

const HEADER: &str =
    "| Role | Target | Version | Copied | Space |\n| --- | --- | --- | --- | --- |\n";

impl Render for Copies {
    fn markdown(&self) -> String {
        match self {
            Copies::Listed { copies } if copies.is_empty() => {
                "No session's space holds a copy of the rules yet.\n".to_owned()
            }
            Copies::Listed { copies } => {
                let mut out = HEADER.to_owned();
                copies.iter().for_each(|c| out.push_str(&row(c)));
                out
            }
            Copies::Refreshed { written } if written.is_empty() => {
                "Every copy is the factory space's version; nothing written.\n".to_owned()
            }
            Copies::Refreshed { written } => {
                let mut out = format!("Wrote {} copies.\n\n{HEADER}", written.len());
                written.iter().for_each(|c| out.push_str(&row(c)));
                out
            }
            Copies::Checked { checked, .. } => {
                format!("All {checked} copies are the factory space's texts at their versions.\n")
            }
        }
    }
}

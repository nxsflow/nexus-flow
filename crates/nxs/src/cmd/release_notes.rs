//! `nxs release-notes [VERSION]` (NXS-415): the release notes embedded in this build, through
//! [`Engine::release_notes`]. Without a version it prints the installed version's notes.

use clap::Args;
use nexus_flow_facade::release_notes::{Notes, ReleaseNotes};
use serde::Serialize;

use crate::error::{CliError, Kind};
use crate::output::{Format, Render, Style};
use crate::Outcome;

/// The arguments of `nxs release-notes`.
#[derive(Debug, Args)]
pub struct ReleaseNotesArgs {
    /// The version whose notes to print, such as 0.700.0 or 0.700.0-beta.2; the installed one
    /// without it.
    version: Option<String>,
}

/// What `nxs release-notes` prints: `{version, ring, markdown}` with `--json`, the notes file as
/// is with `--md`.
#[derive(Debug, Serialize)]
pub struct Record(ReleaseNotes);

impl Render for Record {
    fn markdown(&self) -> String {
        String::new()
    }
}

/// Runs `nxs release-notes` against the notes embedded in this build.
pub fn run(args: ReleaseNotesArgs, format: Format) -> Outcome {
    run_in(&Notes::embedded(), args, format)
}

/// [`run`], against `notes`.
fn run_in(_notes: &Notes, args: ReleaseNotesArgs, format: Format) -> Outcome {
    CliError {
        kind: Kind::NotFound,
        msg: format!("not built yet: {:?}", args.version),
    }
    .outcome(format)
}

#[allow(dead_code)]
fn unused(_: &Style) {}

#[cfg(test)]
#[path = "release_notes_tests.rs"]
mod tests;

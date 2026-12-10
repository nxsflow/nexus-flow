//! `nxs release-notes [VERSION]` (NXS-415): the release notes embedded in this build, through
//! [`Engine::release_notes`]. Without a version it prints the installed version's notes.

use clap::Args;
use nexus_flow_facade::release_notes::{Notes, ReleaseNotes, ReleaseNotesError, Ring};
use nexus_flow_facade::Engine;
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
        self.0.markdown.clone()
    }

    fn pretty(&self, style: &Style) -> String {
        let ring = match self.0.ring {
            Ring::Beta => "beta",
            Ring::Stable => "stable",
        };
        format!(
            "{} {}\n\n{}",
            style.title(&format!("nexus-flow {}", self.0.version)),
            style.dim(&format!("({ring})")),
            self.0.markdown
        )
    }
}

/// Runs `nxs release-notes` against the notes embedded in this build.
pub fn run(args: ReleaseNotesArgs, format: Format) -> Outcome {
    run_in(&Notes::embedded(), args, format)
}

/// [`run`], against `notes`.
fn run_in(notes: &Notes, args: ReleaseNotesArgs, format: Format) -> Outcome {
    match Engine::release_notes_in(notes, args.version.as_deref()) {
        Ok(found) => Outcome {
            stdout: format.render(&Record(found)).into_bytes(),
            stderr: Vec::new(),
            code: 0,
        },
        Err(e) => CliError::from(e).outcome(format),
    }
}

impl From<ReleaseNotesError> for CliError {
    fn from(e: ReleaseNotesError) -> Self {
        let kind = match e {
            ReleaseNotesError::Alpha { .. } | ReleaseNotesError::NotFound { .. } => Kind::NotFound,
            ReleaseNotesError::NotAVersion { .. } => Kind::Validation,
        };
        CliError {
            kind,
            msg: e.to_string(),
        }
    }
}

#[cfg(test)]
#[path = "release_notes_tests.rs"]
mod tests;

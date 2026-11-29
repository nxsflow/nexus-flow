//! `nxs decision show` (RFC 0003, "Reading decisions"), through `Engine::decision`: one decision
//! in full, by handle or object id, with what it supersedes and what superseded it. A handle that
//! names several decisions is refused with their object ids.

use std::path::Path;

use clap::Args;
use nexus_flow_seam::{DataDirError, DecisionKey, Engine, Options};

use super::record::Full;
use crate::block_on::block_on;
use crate::error::CliError;

/// The arguments of `nxs decision show`.
#[derive(Debug, Args)]
pub struct ShowArgs {
    /// The decision's handle, or its object id.
    #[arg(value_name = "handle or id")]
    key: String,
}

/// Reads the decision `args` names.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ShowArgs,
) -> Result<Full, CliError> {
    let engine = block_on(Engine::open_with(dir, options()?))?;
    let decision = block_on(engine.decision(&DecisionKey::from(args.key.as_str())))?;
    Ok(decision.into())
}

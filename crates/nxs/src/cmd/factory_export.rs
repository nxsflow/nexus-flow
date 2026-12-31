//! `nxs factory export <dir>` (RFC 0013, "Commands and the seam"; NXS-639): writes every text of
//! the factory space as a file into `dir`, where a `factory/` folder holds it, through the seam's
//! `engine.factory_export`, and prints each file written. `nxs` never reads the directory back.

use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_facade::{DataDirError, FactoryExported, Options};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Render;

/// The arguments of `nxs factory export`.
#[derive(Debug, Args)]
pub struct ExportArgs {
    /// The directory to write the files into; created when missing.
    dir: PathBuf,
}

/// What `nxs factory export` prints.
#[derive(Debug, Serialize)]
pub struct Export {
    /// The directory, as given.
    dir: String,
    /// Each file written, ordered bytewise by path.
    files: Vec<File>,
}

#[derive(Debug, Serialize)]
struct File {
    path: String,
    target: String,
    version: String,
}

/// Runs `nxs factory export` with `args`.
pub fn export(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ExportArgs,
) -> Result<Export, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let files = block_on(engine.factory_export(&args.dir))?;
    Ok(Export {
        dir: args.dir.display().to_string(),
        files: files.into_iter().map(File::from).collect(),
    })
}

impl From<FactoryExported> for File {
    fn from(f: FactoryExported) -> Self {
        File {
            path: f.path,
            target: f.target,
            version: f.version,
        }
    }
}

impl Render for Export {
    fn markdown(&self) -> String {
        if self.files.is_empty() {
            return format!(
                "The factory space holds no text; nothing was written into {}.\n",
                self.dir
            );
        }
        let mut out = format!(
            "Wrote {} files into {}.\n\n| File | Part | Version |\n| --- | --- | --- |\n",
            self.files.len(),
            self.dir
        );
        for f in &self.files {
            out.push_str(&format!("| {} | {} | {} |\n", f.path, f.target, f.version));
        }
        out
    }
}

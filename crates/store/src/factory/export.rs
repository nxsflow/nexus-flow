//! `nxs factory export <dir>` (RFC 0013, "Where each part goes", "Commands and the seam";
//! NXS-639): every text of the factory space as a file in a directory, where a `factory/` folder
//! holds it ([`Target::file`]), for a person who wants the rules as files on their machine, and to
//! go back to files (RFC 0013, "Going back"). The merge gate's rules and schema are written as
//! the TOML and JSON inside the fenced block their part holds. A file already there is replaced; nothing else in
//! the directory is touched, and `nxs` never reads it back. A retired role is not written.

use std::fs;
use std::path::Path;

use super::read::{self, ReadError};
use super::text::{unfenced, Target};
use crate::opened::Opened;

/// One file the export wrote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exported {
    /// Relative to the directory, `/`-separated, such as `roles/coder.md`.
    pub path: String,
    /// The text, as a proposal's `target` writes it.
    pub target: String,
    /// The version of the text written.
    pub version: String,
}

/// Writes every text of the factory space into `dir`, creating it and its folders; returns the
/// files written, ordered bytewise by path.
pub async fn export(opened: &Opened, dir: &Path) -> Result<Vec<Exported>, ReadError> {
    let mut written = Vec::new();
    for part in read::parts(opened).await? {
        if part.retired {
            continue;
        }
        let Some(target) = Target::parse(&part.target) else {
            continue;
        };
        let shown = read::in_space(opened, &target, None).await?;
        let path = target.file();
        let file = dir.join(&path);
        if let Some(parent) = file.parent() {
            fs::create_dir_all(parent).map_err(|e| io(&file, e))?;
        }
        let contents = unfenced(&shown.markdown, target.fence());
        fs::write(&file, contents).map_err(|e| io(&file, e))?;
        written.push(Exported {
            path,
            target: shown.target,
            version: shown.version,
        });
    }
    written.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(written)
}

fn io(path: &Path, e: std::io::Error) -> ReadError {
    ReadError::Database {
        message: format!("writing {}: {e}", path.display()),
    }
}

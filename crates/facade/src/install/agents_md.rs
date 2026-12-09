//! The line asking for `nxs prime` in the repository's `AGENTS.md`, and the import of `AGENTS.md`
//! in its `CLAUDE.md` (RFC 0001, "Creating and finding a space"; decided by the owner, NXS-326,
//! NXS-337). Each line is appended only when no line of its file is that line yet, and each file is
//! created with only its line when there is none. Nothing else in either file changes, and no
//! marker goes around a line, so v1's managed block (`<!-- BEGIN NEXUS v:1`) stays as it is.

use std::fs;
use std::io;
use std::path::Path;

use crate::install::factory::InstallError;

/// The file at the repository's root that gets the `nxs prime` line.
pub const AGENTS_MD: &str = "AGENTS.md";
/// The file at the repository's root that gets the import of `AGENTS.md`.
pub const CLAUDE_MD: &str = "CLAUDE.md";
/// The line asking every session to run `nxs prime`.
pub const PRIME_LINE: &str = "Run `nxs prime` at the start of every session and after every context compaction, and read its whole output.";
/// The line by which `CLAUDE.md` imports `AGENTS.md` for Claude Code.
pub const IMPORT_LINE: &str = "@AGENTS.md";

/// What `init` did to `AGENTS.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AgentsMd {
    /// The line was appended, or the file created with it.
    Added,
    /// A line of the file already was the line; the file was left as it was.
    Present,
}

/// What `init` did to `CLAUDE.md`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClaudeMd {
    /// `@AGENTS.md` was appended to the file.
    Added,
    /// There was no file; it was created with only `@AGENTS.md`.
    Created,
    /// A line of the file already was `@AGENTS.md`, or the file is `AGENTS.md` itself through a
    /// link; the file was left as it was.
    Present,
}

/// Writes the `nxs prime` line into `AGENTS.md` and the import into `CLAUDE.md` at `root`.
pub fn write(root: &Path) -> Result<(AgentsMd, ClaudeMd), InstallError> {
    let agents = match append(&root.join(AGENTS_MD), PRIME_LINE)? {
        Appended::Present => AgentsMd::Present,
        Appended::Added | Appended::Created => AgentsMd::Added,
    };
    let claude = if same_file(&root.join(CLAUDE_MD), &root.join(AGENTS_MD)) {
        ClaudeMd::Present
    } else {
        match append(&root.join(CLAUDE_MD), IMPORT_LINE)? {
            Appended::Present => ClaudeMd::Present,
            Appended::Added => ClaudeMd::Added,
            Appended::Created => ClaudeMd::Created,
        }
    };
    Ok((agents, claude))
}

enum Appended {
    Added,
    Created,
    Present,
}

/// Appends `line` to the file at `path` unless one of its lines is `line`, ending its last line
/// first when it has no newline; creates the file with only `line` when there is none.
fn append(path: &Path, line: &str) -> Result<Appended, InstallError> {
    let failed = |source| InstallError {
        path: path.to_path_buf(),
        source,
    };
    let mut bytes = match fs::read(path) {
        Ok(bytes) => bytes,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            fs::write(path, format!("{line}\n")).map_err(failed)?;
            return Ok(Appended::Created);
        }
        Err(e) => return Err(failed(e)),
    };
    let present = bytes
        .split(|b| *b == b'\n')
        .any(|l| l.strip_suffix(b"\r").unwrap_or(l) == line.as_bytes());
    if present {
        return Ok(Appended::Present);
    }
    if !bytes.is_empty() && !bytes.ends_with(b"\n") {
        bytes.push(b'\n');
    }
    bytes.extend_from_slice(line.as_bytes());
    bytes.push(b'\n');
    fs::write(path, bytes).map_err(failed)?;
    Ok(Appended::Added)
}

/// Whether `a` and `b` both exist and are one file, as when one links to the other.
fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

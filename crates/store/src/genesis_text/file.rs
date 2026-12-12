//! The step from the space into the local file (RFC 0004, "From the space into the local file",
//! "How this keeps the file the truth"; decided by the owner, NXS-426). After the step from git,
//! nexus-flow writes into the working tree's `factory/GENESIS.md` every block in which the body
//! differs from the base branch's file at the body's `commit`, where the working tree still holds
//! that block as the base branch has it. A block the working tree changed too is not written: the
//! session's own change wins in its working tree. Every block nexus-flow does not write keeps its
//! bytes; a written block takes the form NoCentralDB's rendering gives it. Nothing is staged or
//! committed: the edit reaches the base branch only through a pull request.

use std::fs;
use std::io::Write as _;
use std::path::Path;

use super::blocks::{blocks, merge, ranges};
use super::mark::{into_space, out_of_space};
use super::render::render;
use super::source::{Source, PATH};
use super::GenesisFile;

/// Writes the edits `body` holds against the base branch's `file at commit` (`old`) into the
/// working tree's GENESIS under `root`, and says what it did. `body` holds the mark as the file
/// does; the blocks are compared as the body holds them, and a written block takes the mark's
/// line again.
pub(super) fn write(root: &Path, source: &Source, commit: &str, body: &str) -> GenesisFile {
    let Some(old) = source
        .file_at(commit)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|old| render(&old))
    else {
        return GenesisFile::Skipped;
    };
    let path = root.join(PATH);
    let Ok(local) = fs::read_to_string(&path) else {
        return GenesisFile::LocalChanges;
    };
    let spans = ranges(&local);
    // Each block of the working tree as the rendering writes it, so a block spelled otherwise
    // but read alike is the same block.
    let normal: Vec<String> = spans
        .iter()
        .map(|r| render(&local[r.clone()]).unwrap_or_else(|| local[r.clone()].to_owned()))
        .collect();
    let hunks = merge(&blocks(&old), &normal, &blocks(&into_space(body)));
    if hunks.is_empty() {
        return GenesisFile::Current;
    }
    let conflicted = hunks.iter().any(|h| !h.clean);
    let mut text = local.clone();
    let mut written = false;
    // From the end, so the byte ranges of the regions before stay as they are.
    for hunk in hunks.iter().rev().filter(|h| h.clean) {
        let replacement = out_of_space(&hunk.blocks.join("\n\n"));
        let (from, to, insert) = if hunk.start < hunk.end {
            let (from, to) = (spans[hunk.start].start, spans[hunk.end - 1].end);
            if replacement.is_empty() {
                // A deletion takes the blank line before the region with it.
                let from = text[..from].trim_end_matches('\n').len();
                (from, to, String::new())
            } else {
                (from, to, replacement)
            }
        } else if hunk.start > 0 {
            let at = spans[hunk.start - 1].end;
            (at, at, format!("\n\n{replacement}"))
        } else if let Some(first) = spans.first() {
            (first.start, first.start, format!("{replacement}\n\n"))
        } else {
            (text.len(), text.len(), format!("{replacement}\n"))
        };
        text.replace_range(from..to, &insert);
        written = true;
    }
    if written && text != local && replace(&path, &text).is_err() {
        return GenesisFile::LocalChanges;
    }
    match (written, conflicted) {
        (_, true) => GenesisFile::LocalChanges,
        (true, false) => GenesisFile::Written,
        (false, false) => GenesisFile::Current,
    }
}

/// Writes `text` to `path` through a file beside it, so a reader never sees half a file.
fn replace(path: &Path, text: &str) -> std::io::Result<()> {
    let scratch = path.with_extension("md.nxs-write");
    let mut file = fs::File::create(&scratch)?;
    file.write_all(text.as_bytes())?;
    file.sync_all()?;
    fs::rename(&scratch, path)
}

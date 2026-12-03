//! Reading the decision folder from the commit the base branch points at, through the machine's
//! `git`, with commands that only read the local repository and with lazy fetches turned off, so
//! the move never touches the network. The local branch `<base>` is the base branch; a checkout
//! that has none, such as a fresh clone on another branch, reads `origin/<base>`.

use std::path::Path;
use std::process::{Command, Output};

/// A file of the folder at the base commit.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct FolderFile {
    /// Its name in the folder.
    pub name: String,
    /// Its git blob id.
    pub blob: String,
    pub text: String,
}

/// The commit the base branch `base` points at, in the repository at `dir`: `Ok(None)` when
/// neither the local branch nor `origin`'s tracking branch exists; `Err` when git cannot read the
/// repository.
pub(super) fn base_commit(dir: &Path, base: &str) -> Result<Option<String>, ()> {
    let probe = git(dir, &["rev-parse", "--git-dir"]).ok_or(())?;
    if !probe.status.success() {
        return Err(());
    }
    for reference in [
        format!("refs/heads/{base}"),
        format!("refs/remotes/origin/{base}"),
    ] {
        let spec = format!("{reference}^{{commit}}");
        let out = git(
            dir,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                "--end-of-options",
                &spec,
            ],
        )
        .ok_or(())?;
        if out.status.success() {
            return Ok(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned()));
        }
    }
    Ok(None)
}

/// The Markdown files directly in the folder `folder` at `commit`, by name; none when the commit
/// has no such folder.
pub(super) fn files(dir: &Path, commit: &str, folder: &str) -> Result<Vec<FolderFile>, ()> {
    let spec = format!("{commit}:{folder}");
    let probe = git(dir, &["cat-file", "-t", "--end-of-options", &spec]).ok_or(())?;
    if !probe.status.success() || String::from_utf8_lossy(&probe.stdout).trim() != "tree" {
        return Ok(Vec::new());
    }
    let listing = run(dir, &["ls-tree", "-z", "--end-of-options", &spec])?;
    let mut files = Vec::new();
    for entry in listing.split(|b| *b == 0).filter(|e| !e.is_empty()) {
        let entry = String::from_utf8_lossy(entry);
        let Some((meta, name)) = entry.split_once('\t') else {
            continue;
        };
        let mut meta = meta.split(' ');
        let (Some(_mode), Some(kind), Some(blob)) = (meta.next(), meta.next(), meta.next()) else {
            continue;
        };
        if kind != "blob" || !name.ends_with(".md") {
            continue;
        }
        let bytes = run(dir, &["cat-file", "blob", "--end-of-options", blob])?;
        files.push(FolderFile {
            name: name.to_owned(),
            blob: blob.to_owned(),
            text: String::from_utf8_lossy(&bytes).into_owned(),
        });
    }
    files.sort_by(|a, b| a.name.cmp(&b.name));
    Ok(files)
}

/// Runs git and returns its stdout; `Err` when it fails.
fn run(dir: &Path, args: &[&str]) -> Result<Vec<u8>, ()> {
    let out = git(dir, args).ok_or(())?;
    out.status.success().then_some(out.stdout).ok_or(())
}

/// Runs git in `dir`, with messages in English, no prompt, no optional lock and no lazy fetch;
/// `None` when git cannot be started.
fn git(dir: &Path, args: &[&str]) -> Option<Output> {
    Command::new("git")
        .arg("-C")
        .arg(dir)
        .arg("--no-optional-locks")
        .args(args)
        .env("LC_ALL", "C")
        .env("LANGUAGE", "C")
        .env("GIT_TERMINAL_PROMPT", "0")
        .env("GIT_NO_LAZY_FETCH", "1")
        .output()
        .ok()
}

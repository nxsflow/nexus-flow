//! Where the space's GENESIS comes from (RFC 0004, "From git into the space"): the base branch's
//! `factory/GENESIS.md`, read from the local git and never fetched. The base branch is the
//! remote-tracking branches `refs/remotes/*/<base>`, and the local branch only when the repository
//! has no remote-tracking branch of that name, so a commit nobody pushed is never taken for the
//! base branch. The working tree and the index are never read.

use std::path::{Path, PathBuf};

use crate::git::git;

/// The path of GENESIS, relative to the repository's root.
pub const PATH: &str = "factory/GENESIS.md";

/// The base branch's newest commit that changed GENESIS.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Change {
    /// Its full object id.
    pub commit: String,
    /// Its committer date, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
    pub committed_at: String,
    /// Its title, as git's `%s` writes it.
    pub subject: String,
}

/// The base branch of a checkout, as the local git holds it.
#[derive(Debug)]
pub(crate) struct Source {
    dir: PathBuf,
    /// The refs that stand for the base branch: its remote-tracking branches, or the local one.
    tips: Vec<String>,
}

impl Source {
    /// The base branch `base` of the checkout at `dir`; `None` when git cannot run there.
    pub(crate) fn open(dir: &Path, base: &str) -> Option<Source> {
        let pattern = format!("refs/remotes/*/{base}");
        let out = run(dir, &["for-each-ref", "--format=%(refname)", &pattern])?;
        let mut tips: Vec<String> = String::from_utf8_lossy(&out)
            .lines()
            .filter(|l| !l.is_empty())
            .map(str::to_owned)
            .collect();
        if tips.is_empty() {
            let local = format!("refs/heads/{base}");
            let verify = [
                "rev-parse",
                "--verify",
                "--quiet",
                "--end-of-options",
                &local,
            ];
            if run(dir, &verify).is_some() {
                tips.push(local);
            }
        }
        Some(Source {
            dir: dir.to_path_buf(),
            tips,
        })
    }

    /// The base branch's newest commit that changed GENESIS; `None` when the base branch is
    /// missing or never touched the file.
    pub(crate) fn last_change(&self) -> Option<Change> {
        if self.tips.is_empty() {
            return None;
        }
        let mut args = vec![
            "log",
            "-1",
            "-z",
            "--format=%H%x00%ct%x00%s",
            "--end-of-options",
        ];
        args.extend(self.tips.iter().map(String::as_str));
        args.extend(["--", PATH]);
        let out = run(&self.dir, &args)?;
        let text = String::from_utf8_lossy(&out);
        let mut parts = text.split('\0');
        let commit = parts.next()?.trim().to_owned();
        let seconds: i64 = parts.next()?.trim().parse().ok()?;
        let subject = parts.next().unwrap_or("").to_owned();
        if commit.is_empty() {
            return None;
        }
        Some(Change {
            commit,
            committed_at: utc(seconds)?,
            subject,
        })
    }

    /// Whether the commit `ancestor` is reachable from the commit `of`; `None` when the local git
    /// holds either not, or cannot tell.
    pub(crate) fn is_ancestor(&self, ancestor: &str, of: &str) -> Option<bool> {
        let args = [
            "merge-base",
            "--is-ancestor",
            "--end-of-options",
            ancestor,
            of,
        ];
        match git(&self.dir, &args)?.status.code() {
            Some(0) => Some(true),
            Some(1) => Some(false),
            _ => None,
        }
    }

    /// The bytes of GENESIS at `commit`; `None` when the local git has no such commit, or the
    /// file does not exist there.
    pub(crate) fn file_at(&self, commit: &str) -> Option<Vec<u8>> {
        let spec = format!("{commit}:./{PATH}");
        run(&self.dir, &["cat-file", "blob", &spec])
    }
}

/// `seconds` since the epoch, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
pub(crate) fn utc(seconds: i64) -> Option<String> {
    let at = jiff::Timestamp::from_second(seconds).ok()?;
    Some(at.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
}

/// Runs git in `dir` and returns its stdout; `None` when it fails or cannot run.
fn run(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = git(dir, args)?;
    out.status.success().then_some(out.stdout)
}

//! Reading a checkout's local git for the derived state (RFC 0001, "Derived state"): the commits
//! of the base branch, their titles, and whether a commit is reachable from it. It runs the `git`
//! the machine has, only with commands that read the local repository, and with lazy fetches of
//! a partial clone turned off, so it never touches the network. Every answer is `None` when git
//! cannot give it: no git, or a checkout that is no git repository.
//!
//! One read runs git a fixed number of times however many work links it derives (NXS-595): the
//! branches once when it opens, and the commits reachable from the base branch once, on first
//! use; whether a commit or a branch is reachable is then looked up in memory. Only a commit that
//! is neither a branch nor found by its object id among the reachable ones is asked of git.

use std::cell::OnceCell;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// A checkout's local git, with the tips of its base branch.
#[derive(Debug)]
pub(crate) struct Git {
    dir: PathBuf,
    /// The commits `refs/heads/<base>` and every `refs/remotes/*/<base>` name.
    tips: Vec<String>,
    /// The commit each local and remote-tracking branch names, by its full ref name.
    branches: BTreeMap<String, String>,
    /// The full object ids of the commits reachable from the base branch, read on first use.
    reachable: OnceCell<Option<BTreeSet<String>>>,
}

impl Git {
    /// The git of the checkout at `dir`, on the base branch `base`, local or as any remote's
    /// tracking branch; `None` when `dir` is in no git repository or git cannot run.
    pub(crate) fn open(dir: &Path, base: &str) -> Option<Git> {
        let probe = git(dir, &["rev-parse", "--git-dir"])?;
        if !probe.status.success() {
            return None;
        }
        let mut git = Git {
            dir: dir.to_path_buf(),
            tips: Vec::new(),
            branches: BTreeMap::new(),
            reachable: OnceCell::new(),
        };
        git.branches = git.branches()?;
        git.tips = git.tips(base);
        Some(git)
    }

    /// The titles of every commit reachable from the base branch, as git's `%s` writes them.
    pub(crate) fn titles(&self) -> Option<Vec<String>> {
        if self.tips.is_empty() {
            return Some(Vec::new());
        }
        let mut args = vec!["log", "-z", "--format=%s", "--end-of-options"];
        args.extend(self.tips.iter().map(String::as_str));
        let out = self.run(&args)?;
        let text = String::from_utf8_lossy(&out);
        Some(
            text.split('\0')
                .map(|t| t.trim_start_matches('\n').to_owned())
                .filter(|t| !t.is_empty())
                .collect(),
        )
    }

    /// Every commit reachable from the base branch, newest first: its full object id, its
    /// committer date in strict ISO 8601, and its title as git's `%s` writes it.
    pub(crate) fn commits(&self) -> Option<Vec<(String, String, String)>> {
        if self.tips.is_empty() {
            return Some(Vec::new());
        }
        let mut args = vec!["log", "-z", "--format=%H %cI %s", "--end-of-options"];
        args.extend(self.tips.iter().map(String::as_str));
        let out = self.run(&args)?;
        let text = String::from_utf8_lossy(&out);
        Some(
            text.split('\0')
                .map(|t| t.trim_start_matches('\n'))
                .filter_map(|t| {
                    let (commit, rest) = t.split_once(' ')?;
                    let (at, title) = rest.split_once(' ').unwrap_or((rest, ""));
                    Some((commit.to_owned(), at.to_owned(), title.to_owned()))
                })
                .collect(),
        )
    }

    /// The URL of the remote `name`, as git resolves it; `None` when there is no such remote.
    pub(crate) fn remote_url(&self, name: &str) -> Option<String> {
        let out = self.run(&["remote", "get-url", "--end-of-options", name])?;
        let url = String::from_utf8_lossy(&out).trim().to_owned();
        (!url.is_empty()).then_some(url)
    }

    /// Whether the commit `rev` names is reachable from the base branch; `false` when the local
    /// git has no such commit. A branch's full ref name, or an object id of at least seven hex
    /// digits that names exactly one reachable commit, is looked up in memory; any other `rev` is
    /// resolved by git.
    pub(crate) fn reaches(&self, rev: &str) -> Option<bool> {
        let reachable = self.reachable()?;
        if let Some(commit) = self.branches.get(rev) {
            return Some(reachable.contains(commit));
        }
        if rev.len() >= 7 && rev.bytes().all(|b| b.is_ascii_hexdigit()) {
            let prefix = rev.to_ascii_lowercase();
            let mut found = reachable
                .range(prefix.clone()..)
                .take_while(|c| c.starts_with(&prefix));
            if let (Some(_), None) = (found.next(), found.next()) {
                return Some(true);
            }
        }
        let Some(commit) = self.commit(rev)? else {
            return Some(false);
        };
        Some(reachable.contains(&commit))
    }

    /// Whether the tip of the branch `name` is reachable from the base branch: the local branch,
    /// or, when there is none, any remote's tracking branch of that name. `false` when the local
    /// git has neither.
    pub(crate) fn reaches_branch(&self, name: &str) -> Option<bool> {
        let local = format!("refs/heads/{name}");
        if self.branches.contains_key(&local) {
            return self.reaches(&local);
        }
        for tip in self.remote_refs(name) {
            if self.reaches(tip)? {
                return Some(true);
            }
        }
        Some(false)
    }

    /// The commits the base branch `base` names, locally and on every remote, each once.
    fn tips(&self, base: &str) -> Vec<String> {
        let local = format!("refs/heads/{base}");
        let mut tips: Vec<String> = Vec::new();
        for reference in std::iter::once(local.as_str()).chain(self.remote_refs(base)) {
            if let Some(commit) = self.branches.get(reference) {
                if !tips.contains(commit) {
                    tips.push(commit.clone());
                }
            }
        }
        tips
    }

    /// Every `refs/remotes/<remote>/<name>`, as git's pattern `refs/remotes/*/<name>` finds it.
    fn remote_refs<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.branches.keys().map(String::as_str).filter(move |r| {
            r.strip_prefix("refs/remotes/")
                .and_then(|rest| rest.strip_suffix(name))
                .and_then(|rest| rest.strip_suffix('/'))
                .is_some_and(|remote| !remote.is_empty())
        })
    }

    /// The commit each local and remote-tracking branch names, peeled, by its full ref name.
    fn branches(&self) -> Option<BTreeMap<String, String>> {
        let format =
            "--format=%(refname)%00%(objecttype)%00%(objectname)%00%(*objecttype)%00%(*objectname)";
        let out = self.run(&["for-each-ref", format, "refs/heads", "refs/remotes"])?;
        let text = String::from_utf8_lossy(&out);
        let mut branches = BTreeMap::new();
        for line in text.lines() {
            let fields: Vec<&str> = line.split('\0').collect();
            let [name, kind, object, peeled_kind, peeled] = fields[..] else {
                continue;
            };
            let commit = match (kind, peeled_kind) {
                ("commit", _) => object,
                (_, "commit") => peeled,
                _ => continue,
            };
            branches.insert(name.to_owned(), commit.to_owned());
        }
        Some(branches)
    }

    /// The full object ids of the commits reachable from the base branch.
    fn reachable(&self) -> Option<&BTreeSet<String>> {
        self.reachable
            .get_or_init(|| {
                if self.tips.is_empty() {
                    return Some(BTreeSet::new());
                }
                let mut args = vec!["rev-list", "--end-of-options"];
                args.extend(self.tips.iter().map(String::as_str));
                let out = self.run(&args)?;
                Some(
                    String::from_utf8_lossy(&out)
                        .lines()
                        .filter(|l| !l.is_empty())
                        .map(str::to_owned)
                        .collect(),
                )
            })
            .as_ref()
    }

    /// The full object id of the commit `rev` names; `Some(None)` when it names none.
    fn commit(&self, rev: &str) -> Option<Option<String>> {
        let spec = format!("{rev}^{{commit}}");
        let out = git(
            &self.dir,
            &[
                "rev-parse",
                "--verify",
                "--quiet",
                "--end-of-options",
                &spec,
            ],
        )?;
        if !out.status.success() {
            return Some(None);
        }
        Some(Some(String::from_utf8_lossy(&out.stdout).trim().to_owned()))
    }

    /// Runs git and returns its stdout; `None` when it fails.
    fn run(&self, args: &[&str]) -> Option<Vec<u8>> {
        let out = git(&self.dir, args)?;
        out.status.success().then_some(out.stdout)
    }
}

/// Runs git in `dir`, with messages in English, no prompt, no optional lock and no lazy fetch;
/// `None` when git cannot be started.
pub(crate) fn git(dir: &Path, args: &[&str]) -> Option<Output> {
    #[cfg(any(test, feature = "test-support"))]
    crate::testing::work::git();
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

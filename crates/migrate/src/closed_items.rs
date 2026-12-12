//! Closed items and their work (RFC 0008, "How the ops are replayed"; decided by the owner,
//! NEX-78). v1 records no work for an item, and v1-era commits name v1 item ids in their titles,
//! not the keys the move mints. So after the replay's last op, [`resolve`] finds each closed
//! ticket's work by its v1 id:
//!
//! - A closed ticket is `done` when a commit reachable from the base branch names its v1 id in
//!   its title, as a token standing alone. For each such commit it gets a work link: a merged
//!   `pr` with the pull request's URL and the commit, when the title ends in `(#<n>)` and the
//!   repository's `origin` remote is on GitHub; otherwise a `branch` link named after the base
//!   branch, with the commit.
//! - A closed ticket no such commit names is `canceled`, and keeps its closing comment.
//!
//! Each ticket is resolved in one change of its own, and a ticket that already has a resolution
//! is left as it is, so a pass that stopped can run again.

use nexus_flow_store::migration::closed::{self, Base, BaseCommit, MovedWork, Resolution};
use nexus_flow_store::migration::replay::{MovedTickets, ReplayError};
use nexus_flow_store::opened::Opened;

/// The GitHub host, the one whose squash titles name a pull request by `(#<n>)`.
const GITHUB: &str = "github.com";

/// Why the closed tickets could not be resolved.
#[derive(Debug)]
pub enum ClosedError {
    /// The move runs without a checkout git can read, so no commit can be found. Nothing is
    /// written.
    NoGit,
    /// The store refused or failed a write; the tickets resolved before it stay resolved.
    Write(ReplayError),
}

impl std::fmt::Display for ClosedError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            ClosedError::NoGit => write!(
                f,
                "the move cannot read the base branch from the checkout's git, so it cannot find the work of closed v1 items"
            ),
            ClosedError::Write(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for ClosedError {}

impl From<ReplayError> for ClosedError {
    fn from(e: ReplayError) -> Self {
        ClosedError::Write(e)
    }
}

/// How many closed tickets a pass resolved, by resolution.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Resolved {
    pub done: usize,
    pub canceled: usize,
}

/// Resolves every closed ticket of `moved` that has no resolution yet, in the repository space of
/// `opened`, from the commits of its checkout's base branch.
pub async fn resolve(opened: &Opened, moved: &MovedTickets) -> Result<Resolved, ClosedError> {
    let base = closed::base(opened).ok_or(ClosedError::NoGit)?;
    let github = base.origin.as_deref().and_then(github);
    let mut resolved = Resolved::default();
    for v1_id in closed::unresolved(opened, moved).await? {
        let work = work(&base, github.as_deref(), &v1_id);
        let resolution = if work.is_empty() {
            resolved.canceled += 1;
            Resolution::Canceled
        } else {
            resolved.done += 1;
            Resolution::Done(work)
        };
        closed::resolve(opened, moved, &v1_id, &resolution).await?;
    }
    Ok(resolved)
}

/// The work links of the v1 item `v1_id`: one for each commit of `base` that names it, oldest
/// first. `github` is the repository's GitHub URL, when `origin` is on GitHub.
pub(crate) fn work(base: &Base, github: Option<&str>, v1_id: &str) -> Vec<MovedWork> {
    base.commits
        .iter()
        .rev()
        .filter(|c| closed::names_v1_id(&c.title, v1_id))
        .map(|c| link(c, github, &base.branch))
        .collect()
}

/// The work link of the commit `commit`.
fn link(commit: &BaseCommit, github: Option<&str>, base: &str) -> MovedWork {
    match (github, squashed(&commit.title)) {
        (Some(repo), Some(number)) => MovedWork::Pr {
            url: format!("{repo}/pull/{number}"),
            commit: commit.clone(),
        },
        _ => MovedWork::Branch {
            name: base.to_owned(),
            commit: commit.clone(),
        },
    }
}

/// The PR number of a title that ends in `(#<n>)`, as GitHub's squash merge writes it.
fn squashed(title: &str) -> Option<u64> {
    let (_, digits) = title.trim_end().strip_suffix(')')?.rsplit_once("(#")?;
    if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    digits.parse().ok()
}

/// The web URL of the GitHub repository the remote URL `url` names, such as
/// `https://github.com/acme/widgets`; `None` for a remote that is not on GitHub.
pub(crate) fn github(url: &str) -> Option<String> {
    let url = url.trim();
    let path = if let Some(rest) = url.strip_prefix("git@") {
        rest.strip_prefix(GITHUB)?.strip_prefix(':')?
    } else {
        let (scheme, rest) = url.split_once("://")?;
        if !["https", "http", "ssh", "git"].contains(&scheme) {
            return None;
        }
        let rest = rest.rsplit_once('@').map_or(rest, |(_, host)| host);
        let (host, path) = rest.split_once('/')?;
        let host = host.split(':').next()?;
        if !host.eq_ignore_ascii_case(GITHUB) {
            return None;
        }
        path
    };
    let path = path.trim_end_matches('/');
    let path = path.strip_suffix(".git").unwrap_or(path);
    let mut parts = path.split('/');
    let (Some(owner), Some(repo), None) = (parts.next(), parts.next(), parts.next()) else {
        return None;
    };
    if owner.is_empty() || repo.is_empty() {
        return None;
    }
    Some(format!("https://{GITHUB}/{owner}/{repo}"))
}

#[cfg(test)]
mod tests {
    use super::{github, squashed};

    #[test]
    fn a_github_remote_is_read_in_each_form_git_writes() {
        let repo = Some("https://github.com/acme/widgets".to_owned());
        for url in [
            "git@github.com:acme/widgets.git",
            "git@github.com:acme/widgets",
            "https://github.com/acme/widgets.git",
            "https://github.com/acme/widgets/",
            "https://token@github.com/acme/widgets.git",
            "ssh://git@github.com/acme/widgets.git",
            "ssh://git@github.com:22/acme/widgets.git",
        ] {
            assert_eq!(github(url), repo, "{url}");
        }
    }

    #[test]
    fn a_remote_off_github_has_no_github_url() {
        for url in [
            "https://git.example.org/acme/widgets.git",
            "git@gitlab.com:acme/widgets.git",
            "https://github.com.example.org/acme/widgets.git",
            "https://github.com/acme",
            "https://github.com/acme/widgets/tree/main",
            "/srv/git/widgets.git",
            "file:///srv/git/github.com/acme/widgets.git",
        ] {
            assert_eq!(github(url), None, "{url}");
        }
    }

    #[test]
    fn a_squash_title_ends_in_its_pr_number() {
        assert_eq!(squashed("6j6v.pzkb — fix (#12)"), Some(12));
        assert_eq!(squashed("6j6v.pzkb — fix (#12)  "), Some(12));
        assert_eq!(squashed("6j6v.pzkb (#12) — fix"), None);
        assert_eq!(squashed("6j6v.pzkb — fix (#)"), None);
        assert_eq!(squashed("6j6v.pzkb — fix (#1a)"), None);
    }
}

//! "On main" (RFC 0002, "Derived state"; RFC 0001, "Derived state"), read from the checkout's
//! local git and never fetched, so it is as fresh as the last `git fetch` of the base branch.
//!
//! - A done ticket is on main when a commit reachable from the base branch names its key in its
//!   title, a range included, or, for a moved ticket, its v1 id (RFC 0008, "Closed items and
//!   their work"); when one of its PR or branch work links is on main (NXS-450, the owner's
//!   option A, for a ticket whose commits name it by a key it no longer has); or when it has work
//!   links and every one is an artifact. A ticket that is not done is not on main.
//! - A PR is on main when its recorded commit is reachable from the base branch, or, without one,
//!   when a commit on the base branch names the ticket's key and the PR's number, `(#143)`. The
//!   PR's number is the last segment of its URL's path, when that is a number.
//! - A branch is on main when its tip is reachable: the local branch, or without one any remote's
//!   tracking branch of that name.
//! - An artifact always is.
//! - A decision's pull request is merged when a commit on the base branch has its squash or merge
//!   title (RFC 0003, "Derived state"), [`Main::merged`]; the decisions module combines that with
//!   the triggering ticket's "on main".
//!
//! The base branch is `[git] base`, the local branch and every remote's tracking branch of that
//! name. Without a checkout every value is `None`, not known. A checkout git cannot read, such as
//! one that is no git repository, knows only what needs no git: artifacts, and that a ticket that
//! is not done is not on main.

use std::cell::OnceCell;

use super::titles::Title;
use crate::git::Git;
use crate::opened::Opened;
use crate::tickets::keys::Key;
use crate::tickets::WorkLink;

/// What "on main" is read from, for one read.
pub(crate) enum Main {
    /// No checkout: nothing is known.
    Unknown,
    /// A checkout, with its git when git can read it.
    Checkout {
        git: Option<Git>,
        /// The base branch's titles, read once, on first use.
        titles: OnceCell<Option<Vec<Title>>>,
    },
}

impl Main {
    /// What the checkout of `opened`, if any, says about "on main".
    pub(crate) fn of(opened: &Opened) -> Main {
        match opened.checkout() {
            None => Main::Unknown,
            Some(checkout) => Main::Checkout {
                git: Git::open(&checkout.path, &checkout.base),
                titles: OnceCell::new(),
            },
        }
    }

    /// Whether the ticket with the stored key `key`, and the v1 id `v1_id` when the move brought
    /// it, is on main, given whether it is `done`, and each of its work links `links`, whose own
    /// `on_main` this sets.
    pub(crate) fn ticket(
        &self,
        key: &str,
        v1_id: Option<&str>,
        done: bool,
        links: &mut [WorkLink],
    ) -> Option<bool> {
        let key = key.parse::<Key>().ok();
        for link in links.iter_mut() {
            link.on_main = self.link(key.as_ref(), link);
        }
        if let Main::Unknown = self {
            return None;
        }
        if !done {
            return Some(false);
        }
        if !links.is_empty() && links.iter().all(|l| l.kind == "artifact") {
            return Some(true);
        }
        if links
            .iter()
            .any(|l| matches!(l.kind.as_str(), "pr" | "branch") && l.on_main == Some(true))
        {
            return Some(true);
        }
        let titles = self.titles()?;
        Some(titles.iter().any(|t| {
            key.as_ref().is_some_and(|k| t.names(k)) || v1_id.is_some_and(|id| t.names_v1_id(id))
        }))
    }

    /// Whether "on main" can be known at all: `false` without a checkout.
    pub(crate) fn known(&self) -> bool {
        matches!(self, Main::Checkout { .. })
    }

    /// Whether a commit reachable from the base branch has the title GitHub writes when it merges
    /// the PR at `url`: one that ends with `(#n)` or starts with `Merge pull request #n`. A URL
    /// that ends in no number has no such commit.
    pub(crate) fn merged(&self, url: &str) -> Option<bool> {
        let Main::Checkout { .. } = self else {
            return None;
        };
        let Some(number) = number(url) else {
            return Some(false);
        };
        Some(self.titles()?.iter().any(|t| t.merges_pr(number)))
    }

    /// Whether the work link `link` of the ticket with `key` is on main.
    fn link(&self, key: Option<&Key>, link: &WorkLink) -> Option<bool> {
        let Main::Checkout { git, .. } = self else {
            return None;
        };
        match link.kind.as_str() {
            "artifact" => Some(true),
            "pr" => match &link.commit {
                Some(commit) => git.as_ref()?.reaches(commit),
                None => {
                    let (Some(key), Some(number)) = (key, link.url.as_deref().and_then(number))
                    else {
                        return Some(false);
                    };
                    Some(
                        self.titles()?
                            .iter()
                            .any(|t| t.names(key) && t.names_pr(number)),
                    )
                }
            },
            "branch" => match &link.branch {
                Some(name) => git.as_ref()?.reaches_branch(name),
                None => Some(false),
            },
            _ => Some(false),
        }
    }

    /// The titles of the base branch's commits; `None` when git cannot read them.
    fn titles(&self) -> Option<&[Title]> {
        let Main::Checkout { git, titles } = self else {
            return None;
        };
        titles
            .get_or_init(|| {
                let read = git.as_ref()?.titles()?;
                Some(read.iter().map(|t| Title::parse(t)).collect())
            })
            .as_deref()
    }
}

/// The PR number of the URL `url`: the last segment of its path, when that is a number.
fn number(url: &str) -> Option<u64> {
    let path = url.split(['?', '#']).next()?.trim_end_matches('/');
    let last = path.rsplit('/').next()?;
    if last.is_empty() || !last.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    last.parse().ok()
}

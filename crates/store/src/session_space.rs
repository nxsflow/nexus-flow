//! The repository space of a checkout whose `nexus-flow.toml` names none, as pm's session holds it
//! once manufakt.io's page paired it (RFC 0012, "What the session's `nxs sync` does"; NXS-623).
//! The page added the session to exactly one repository space, and a session creates none (RFC
//! 0011, "Out of scope"), so nothing is chosen and nothing is asked:
//!
//! - [`find`] reads the session's database off the network, once its spaces are caught up: the
//!   repository spaces it holds whose origin has the checkout's key ("When two origins are the
//!   same"). The page's rule of the account's own space already chose among them, so the
//!   session's role there, `pm`, is not checked again.
//! - [`write`] names that space in a new `nexus-flow.toml`, with `[sync] stage` and `[sync]
//!   account`, as the device's find step writes them (NXS-605).

use std::path::Path;

use crate::config::Config;
use crate::id::SpaceId;
use crate::memory_spaces;
use crate::open::InitError;
use crate::opened::Opened;
use crate::origin;
use crate::repo_root::{RepoRoot, RootError};
use crate::space_kind::SpaceKind;

/// What [`find`] found for a checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// The one repository space of the checkout's origin the session holds.
    One(SpaceId),
    /// No repository space of the checkout's origin, or a checkout without an origin.
    None,
    /// Two or more, in the order of their ids, which the page never adds a session to.
    Several(Vec<SpaceId>),
}

/// The root of the checkout at or above `dir`, or `dir` itself when no `nexus-flow.toml` is found
/// from it upward, as `nxs init` takes it.
fn root_of(dir: &Path) -> Result<RepoRoot, RootError> {
    match RepoRoot::find(dir) {
        Ok(root) => Ok(root),
        Err(RootError::NotFound { .. }) => Ok(RepoRoot::at(dir)),
        Err(e) => Err(e),
    }
}

/// The repository spaces of the origin of the checkout at or above `dir` that `opened`'s
/// database holds, off the network.
pub async fn find(opened: &Opened, dir: &Path) -> Result<Found, InitError> {
    let root = root_of(dir)?;
    let Some(origin) = origin::of_checkout(root.path()) else {
        return Ok(Found::None);
    };
    let key = origin.key();
    let mut spaces: Vec<SpaceId> = memory_spaces::listed(opened)
        .await?
        .into_iter()
        .filter(|listed| {
            listed.kind == Some(SpaceKind::Repository)
                && listed.origin.as_ref().is_some_and(|o| o.key() == key)
        })
        .map(|listed| listed.space)
        .collect();
    spaces.sort();
    Ok(match spaces.len() {
        0 => Found::None,
        1 => Found::One(spaces.remove(0)),
        _ => Found::Several(spaces),
    })
}

/// Writes a new `nexus-flow.toml` at the root of the checkout at or above `dir`, naming `space`,
/// with `[sync] stage` and `[sync] account` when they are given. A checkout whose file already
/// exists is refused, and nothing is written.
pub fn write(
    dir: &Path,
    space: SpaceId,
    stage: Option<&str>,
    account: Option<&str>,
) -> Result<(), InitError> {
    let root = root_of(dir)?;
    let mut config = Config::new(space.to_string());
    config.stage = stage.map(str::to_owned);
    config.account = account.map(str::to_owned);
    config.write_new(root.path())?;
    Ok(())
}

//! The space of a checkout whose `nexus-flow.toml` names none, found among the account's spaces
//! once the device is in the person's account (RFC 0012, "The space, found or created"; NXS-605):
//! `nxs init` folds into `nxs sync`, which joins the account's space of the checkout's origin, or
//! creates the space when the account holds none.
//!
//! - [`find`] reads the device's database off the network, once the account's spaces are caught
//!   up: the candidates are the repository spaces whose origin has the checkout's key, that the
//!   person's account created and where the device's role reads `owner` or `developer`, the rule
//!   of the merge's candidates (`crate::space_merge`). Without a candidate, the spaces of that
//!   origin another account created are a teammate's, and the caller creates nothing.
//! - [`join`] names a candidate in a new `nexus-flow.toml`, and refuses any other space.
//!
//! Creating the space is `nxs init`'s own step (`crate::space::init`), run once the device is in
//! the person's account, so the space is created there at once and never re-homed.

use std::path::Path;

use crate::config::Config;
use crate::data_dir::DataDir;
use crate::open::{open_db, DeviceKeys};
use crate::origin;
use crate::repo_root::{RepoRoot, RootError};
use crate::space_merge::{self, Candidate, MergeError};

/// What [`find`] found for a checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Found {
    /// The spaces the checkout may join: one, or more for the person to choose from.
    Candidates(Vec<Candidate>),
    /// No candidate, but spaces of the checkout's origin that another account created.
    Teammate(Vec<Candidate>),
    /// No space of the checkout's origin, or a checkout without an origin.
    None,
}

/// The root of the checkout at or above `dir`, or `dir` itself when no `nexus-flow.toml` is
/// found from it upward, as `nxs init` takes it.
fn root_of(dir: &Path) -> Result<RepoRoot, RootError> {
    match RepoRoot::find(dir) {
        Ok(root) => Ok(root),
        Err(RootError::NotFound { .. }) => Ok(RepoRoot::at(dir)),
        Err(e) => Err(e),
    }
}

/// The spaces the device's database holds for the checkout at or above `dir`, by its origin, off
/// the network.
pub async fn find(dir: &Path, data: &DataDir, keys: DeviceKeys) -> Result<Found, MergeError> {
    #[cfg(not(target_arch = "wasm32"))]
    let _scope = crate::database_lock::Scope::start();
    let root = root_of(dir)?;
    root.check_data_dir(data)?;
    let Some(origin) = origin::of_checkout(root.path()) else {
        return Ok(Found::None);
    };
    if !data.device().exists() {
        return Ok(Found::None);
    }
    let db = open_db(data, keys, None).await?;
    let (candidates, others) = space_merge::of_origin(&db, &origin).await?;
    Ok(match (candidates.is_empty(), others.is_empty()) {
        (false, _) => Found::Candidates(candidates),
        (true, false) => Found::Teammate(others),
        (true, true) => Found::None,
    })
}

/// Names the space `space` in a new `nexus-flow.toml` at the root of the checkout at or above
/// `dir`, when it is one of the candidates [`find`] gives. A space that is no candidate, or a
/// checkout whose file already exists, is refused, and nothing is written.
pub async fn join(
    dir: &Path,
    data: &DataDir,
    keys: DeviceKeys,
    space: &str,
) -> Result<(), MergeError> {
    let candidate = match find(dir, data, keys).await? {
        Found::Candidates(candidates) => candidates.into_iter().any(|c| c.space == space),
        Found::Teammate(_) | Found::None => false,
    };
    if !candidate {
        return Err(MergeError::NotMergeable(format!(
            "{space} is no space of this checkout's origin that your account created and this device may write"
        )));
    }
    let root = root_of(dir)?;
    Config::new(space).write_new(root.path())?;
    Ok(())
}

//! The repository space of pm's session in a checkout whose `nexus-flow.toml` names none, once
//! manufakt.io's page paired it (RFC 0012, "What the session's `nxs sync` does"; NXS-623): the
//! space is found by the checkout's origin among those the session holds, and named in a new
//! `nexus-flow.toml` with the steps `nxs init` runs in the checkout.

use std::path::Path;

use nexus_flow_store::repo_root::{RepoRoot, RootError};
use nexus_flow_store::session_space::{self, Found};
use nexus_flow_store::space::InitError;

use crate::engine::{Engine, Error};
use crate::install::agents_md;
use crate::install::factory::{self, Defaults};
use crate::SpaceId;

impl Engine {
    /// The repository spaces of the origin of the checkout at or above `repository` that this
    /// engine's database holds, read off the network: a session's engine on no space, once its
    /// spaces are caught up ([`Engine::all_caught_up`]).
    pub async fn session_find_space(&self, repository: &Path) -> Result<Found, Error> {
        Ok(session_space::find(&self.opened, repository).await?)
    }

    /// Names `space` in a new `nexus-flow.toml` for the checkout at or above `repository`, with
    /// `[sync] stage` when `stage` is given and `[sync] account` as the account this engine's
    /// member belongs to, then writes what `nxs init` writes outside the space: the factory's
    /// install and the `nxs prime` line in `AGENTS.md` with its import in `CLAUDE.md`, each leaving
    /// a file that holds it as it is. A checkout whose file already exists is refused, and nothing
    /// is written.
    pub fn session_join_space(
        &self,
        repository: &Path,
        space: SpaceId,
        stage: Option<&str>,
    ) -> Result<(), Error> {
        let account = self.account_identity();
        session_space::write(repository, space, stage, account.as_deref())?;
        let root =
            RepoRoot::find(repository).map_err(|e: RootError| Error::Open(InitError::from(e)))?;
        factory::install(root.path(), &Defaults::embedded(), false).map_err(Error::Install)?;
        agents_md::write(root.path()).map_err(Error::Install)?;
        Ok(())
    }
}

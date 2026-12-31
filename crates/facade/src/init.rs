//! `init`, the seam's counterpart of `nxs init` (RFC 0001, "Creating and finding a space"):
//! gives the repository at or above a folder its space, creating the space and `nexus-flow.toml`
//! when the repository has none, and otherwise naming the space the file already holds. It ends
//! with the factory's install into the repository's factory space (RFC 0013, "Installing the
//! shipped defaults"), the factory's install into `factory/` (RFC 0006), which `nxs prime` reads
//! until it reads the factory space, and then GENESIS's create (RFC 0004, "Installing the
//! template"), all without `update`, so it never replaces a text that is there, and last writes the
//! `nxs prime` line into `AGENTS.md` and the import of `AGENTS.md` into `CLAUDE.md` where they are
//! missing.
//!
//! As with `Engine::open`, `init` takes the data directory from the environment and keeps the
//! device's keys in the platform's key store, and `init_with` names both.

use std::path::Path;

use nexus_flow_store::repo_root::RepoRoot;
use nexus_flow_store::space::{self, InitError, InitReport, SyncMode};

use nexus_flow_store::factory::proposal::ProposalError;
use nexus_flow_store::factory::read::ReadError;
use nexus_flow_store::tickets::keys::KeyError;

use crate::engine::{Engine, Error, Options};
use crate::genesis;
use crate::install::agents_md::{self, AgentsMd, ClaudeMd};
use crate::install::factory::{self, Defaults};
use crate::install::space as space_install;

/// What `init` did: the space's part, then the factory's install and GENESIS's create.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Init {
    /// The repository space's id, as `nexus-flow.toml` names it.
    pub space: String,
    /// Whether this call created the space; `false` when the file already named one.
    pub created: bool,
    /// Whether this device's database holds the space: `false` in a checkout whose
    /// `nexus-flow.toml` names a space this device never held, which `nxs sync` gets once the
    /// device is in an account that holds it (NXS-670).
    pub held: bool,
    /// How the space syncs.
    pub sync: SyncMode,
    /// Whether the root holds a v1 workspace, `.nxs/`, which was left as it was.
    pub v1_workspace: bool,
    /// The files only v1 writes into the tree that the root holds, as paths relative to it:
    /// `NEXUS_MEMORY.md` with v1's generated header, `.nxs-personas/`, and `AGENTS.md` or
    /// `CLAUDE.md` with v1's managed block (RFC 0008). Empty in a repository that never used v1.
    pub v1_markers: Vec<String>,
    /// The identity of the device's account, 64 lowercase hex digits, by which a relay's
    /// allowlist admits it (NoCentralDB RFC 0015); `None` while the device waits to be paired.
    pub account_identity: Option<String>,
    /// What the factory's install into the factory space did, as
    /// `engine.factory_install(Some(repository), false)` reports it; empty when the factory space
    /// is not held yet, as in a checkout of a space whose factory space has not synced.
    pub factory_space: space_install::Report,
    /// What the factory's install into `factory/` did, which `nxs prime` reads until it reads the
    /// factory space.
    pub factory: factory::Report,
    /// What GENESIS's create did, as `Engine::genesis_create(_, false)` reports it. When it
    /// [refuses](genesis::Report::is_refused), GENESIS is tracked in git but missing, and nothing
    /// was written there.
    pub genesis: genesis::Report,
    /// What `init` did to `AGENTS.md` at the repository's root: added the `nxs prime` line, or
    /// found it present.
    pub agents_md: AgentsMd,
    /// What `init` did to `CLAUDE.md` at the repository's root: added `@AGENTS.md`, created the
    /// file with it, or found it present.
    pub claude_md: ClaudeMd,
}

/// Gives the repository at or above `dir` its space, then installs the factory and GENESIS, and
/// writes the `nxs prime` line into `AGENTS.md` and its import into `CLAUDE.md`.
/// When no `nexus-flow.toml` is found from `dir` upward, `dir` becomes the root.
pub async fn init(dir: &Path) -> Result<Init, Error> {
    init_with(dir, Options::from_env()?).await
}

/// [`init`], with the data directory and keys `options` names.
pub async fn init_with(dir: &Path, options: Options) -> Result<Init, Error> {
    let InitReport {
        space,
        created,
        held,
        sync,
        v1_workspace,
        v1_markers,
        account_identity,
    } = space::init(dir, &options.data, options.keys.clone()).await?;
    let root = RepoRoot::find(dir).map_err(InitError::Root)?;
    let empty = || space_install::Report {
        parts: Vec::new(),
        files: Vec::new(),
    };
    // A space `nexus-flow.toml` names that this database does not hold yet gets its defaults
    // once a sync brought it; an agent's init, such as pm's, leaves the install to a person's device: only a person
    // writes into the factory space.
    let factory_space = match Engine::open_with(root.path(), options).await {
        Err(e) => return Err(e),
        Ok(engine) => match engine.factory_install(Some(root.path()), false).await {
            Err(Error::FactoryProposal(
                ProposalError::Read(ReadError::SpaceMissing | ReadError::SpaceNotHeld { .. })
                | ProposalError::Key(KeyError::NotHeld { .. })
                | ProposalError::NeedsAPerson { .. },
            )) => empty(),
            report => report?,
        },
    };
    let factory =
        factory::install(root.path(), &Defaults::embedded(), false).map_err(Error::Install)?;
    let genesis = genesis::create(root.path(), false).map_err(Error::Genesis)?;
    let (agents_md, claude_md) = agents_md::write(root.path()).map_err(Error::Install)?;
    Ok(Init {
        space,
        created,
        held,
        sync,
        v1_workspace,
        v1_markers,
        account_identity,
        factory_space,
        factory,
        genesis,
        agents_md,
        claude_md,
    })
}

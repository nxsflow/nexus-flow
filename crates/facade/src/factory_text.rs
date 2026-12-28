//! A repository's rules on the seam (RFC 0013, "Commands and the seam"): each method the
//! counterpart of its `nxs factory` command. Each read takes the factory space from the open
//! engine's repository space and its `spaceFactory` record, from the local copy, so an engine
//! without a checkout, such as a browser's, reads the same as `nxs`. A later read of another
//! space's factory, such as a coordination's, comes as a method of its own beside these.

use nexus_flow_store::factory::read::{self, History, Part, Shown};

use crate::engine::{Engine, Error};

impl Engine {
    /// Every part of the repository's factory space that holds a text, with its version, its last
    /// change and the proposal open for it: `nxs factory list`.
    pub async fn factory_parts(&self) -> Result<Vec<Part>, Error> {
        Ok(read::parts(&self.opened).await?)
    }

    /// The text of `target` as it stands, or at the version `at`, rebuilt from its history:
    /// `nxs factory show`. A database that is no member of the factory space, such as a role
    /// session's, fails with `factory_space_not_held`.
    pub async fn factory_part(&self, target: &str, at: Option<&str>) -> Result<Shown, Error> {
        Ok(read::part(&self.opened, target, at).await?)
    }

    /// The changes of `target`, newest first, with their gaps: `nxs factory history`.
    pub async fn factory_history(&self, target: &str) -> Result<History, Error> {
        Ok(read::history(&self.opened, target).await?)
    }
}

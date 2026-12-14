//! The seam's counterparts of `nxs migrate --from-linear` (NXS-427): [`Engine::migrate_linear`]
//! and [`Engine::migrate_linear_check`], each taking [`LinearImportOptions`] and returning the
//! import's report.
//!
//! The import takes the engine by value: it closes its database, since the import opens the
//! device's own through its relay on loopback, as the move does. The check reads through the open
//! engine and writes nothing. Both run as the device's member, on the repository the engine is
//! open on; an engine open as a session's member is refused with `not_admin`.

use std::path::PathBuf;

use nexus_flow_migrate::linear::command::{self, LinearCommand, LinearCommandError};
use nexus_flow_migrate::linear::report::ImportReport;
use nexus_flow_store::repo_root::RootError;

use crate::engine::Engine;

/// What `Engine::migrate_linear` and `migrate_linear_check` take.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinearImportOptions {
    /// The snapshot `cargo xtask linear-export` wrote: `--from-linear`.
    pub snapshot: PathBuf,
    /// The tag the keys are minted with: `--tag`.
    pub tag: String,
}

impl Engine {
    /// Imports the Linear snapshot `options` names into the repository space the engine is open
    /// on, and reports what it wrote, as `nxs migrate --from-linear` does.
    pub async fn migrate_linear(
        self,
        options: LinearImportOptions,
    ) -> Result<ImportReport, LinearCommandError> {
        let command = self.linear_command(options)?;
        drop(self);
        command::import(&command).await
    }

    /// Reports what [`Engine::migrate_linear`] would write, or refuses as it would, and writes
    /// nothing, as `nxs migrate --from-linear --check` does.
    pub async fn migrate_linear_check(
        &self,
        options: LinearImportOptions,
    ) -> Result<ImportReport, LinearCommandError> {
        let command = self.linear_command(options)?;
        command::check(&command, &self.opened).await
    }

    fn linear_command(
        &self,
        options: LinearImportOptions,
    ) -> Result<LinearCommand, LinearCommandError> {
        let dir = self
            .opened
            .checkout()
            .map(|c| c.path.clone())
            .ok_or_else(|| {
                LinearCommandError::NoSpace(RootError::NotFound {
                    start: PathBuf::new(),
                })
            })?;
        let keys = self
            .opened
            .device_keys()
            .cloned()
            .ok_or(LinearCommandError::NotAdmin)?;
        Ok(LinearCommand {
            dir,
            data: self.data().cloned().ok_or(LinearCommandError::NotAdmin)?,
            keys,
            snapshot: options.snapshot,
            tag: options.tag,
        })
    }
}

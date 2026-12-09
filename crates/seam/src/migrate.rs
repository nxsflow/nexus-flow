//! The seam's counterparts of `nxs migrate` (RFC 0008, "The library seam").

use std::path::PathBuf;

use crate::engine::{Engine, Error};
use nexus_flow_migrate::report::MigrationReport;

/// What `Engine::migrate`, `migrate_check` and `migrate_undo` take.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrateOptions {
    /// A v1 workspace (a `.nxs/` folder) other than the repository's own: `--from`.
    pub from: Option<PathBuf>,
}

impl Engine {
    /// `nxs migrate`.
    pub async fn migrate(self, options: MigrateOptions) -> Result<MigrationReport, Error> {
        let _ = options;
        Err(Error::Migrate)
    }

    /// `nxs migrate --check`.
    pub async fn migrate_check(&self, options: MigrateOptions) -> Result<MigrationReport, Error> {
        let _ = options;
        Err(Error::Migrate)
    }

    /// `nxs migrate --undo`.
    pub async fn migrate_undo(self, options: MigrateOptions) -> Result<MigrationReport, Error> {
        let _ = options;
        Err(Error::Migrate)
    }
}

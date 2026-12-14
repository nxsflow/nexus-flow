//! The seam's counterparts of `nxs migrate` (RFC 0008, "The library seam"): [`Engine::migrate`],
//! [`Engine::migrate_check`] and [`Engine::migrate_undo`], each taking [`MigrateOptions`] and
//! returning the command's report.
//!
//! The move and the undo take the engine by value: they close its database, since the run opens
//! the device's own through its relay on loopback (RFC 0008, "The run's own relay"). The check
//! reads through the open engine and writes nothing. Each runs as the device's member, on the
//! repository the engine is open on; an engine open as a session's member is refused with
//! `not_admin`, as only a device that is an admin of the repository space moves a workspace.
//!
//! A refusal with `verification_failed`, from the move or the check, carries the run's whole
//! report, its mismatches included: [`crate::MigrateError::report`]
//! of the error in `Error::Migrate` (decided by the owner, NXS-394). The report of the undo lists
//! every deleted ticket that a member other than the migration member changed, as
//! `changed_after_move`.

use std::path::PathBuf;

use nexus_flow_migrate::command::{self, Command, CommandError};
use nexus_flow_migrate::report::probes::Surroundings;
use nexus_flow_migrate::report::MigrationReport;
use nexus_flow_store::repo_root::RootError;
use nexus_flow_store::sync;
use nexus_flow_store::tickets::time;

use crate::engine::{Engine, Error};

/// What `Engine::migrate`, `migrate_check` and `migrate_undo` take.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MigrateOptions {
    /// A v1 workspace (a `.nxs/` folder) other than the repository's own: `--from`.
    pub from: Option<PathBuf>,
}

impl Engine {
    /// Moves the v1 workspace of the repository the engine is open on, or the one `from` names,
    /// carries on a run that stopped, or catches up the replica's late ops, and reports, as
    /// `nxs migrate` does.
    pub async fn migrate(self, options: MigrateOptions) -> Result<MigrationReport, Error> {
        let command = self.command(options)?;
        drop(self);
        command::migrate(&command).await.map_err(Error::Migrate)
    }

    /// Reports what [`Engine::migrate`] would do, or refuses as it would, and writes nothing, as
    /// `nxs migrate --check` does.
    pub async fn migrate_check(&self, options: MigrateOptions) -> Result<MigrationReport, Error> {
        let command = self.command(options)?;
        command::check(&command, &self.opened)
            .await
            .map_err(Error::Migrate)
    }

    /// Rolls the move back on this replica and reports the run it undid, as `nxs migrate --undo`
    /// does.
    ///
    /// The decision that supersedes the run's names the device's member as who decided it: the
    /// device has no role record to name instead.
    pub async fn migrate_undo(self, options: MigrateOptions) -> Result<MigrationReport, Error> {
        let command = self.command(options)?;
        let device = sync::report(&self.opened).await?.member;
        drop(self);
        command::undo(&command, device.as_deref())
            .await
            .map_err(Error::Migrate)
    }

    fn command(&self, options: MigrateOptions) -> Result<Command, Error> {
        let dir = self
            .opened
            .checkout()
            .map(|c| c.path.clone())
            .ok_or_else(|| {
                Error::Migrate(CommandError::NoSpace(RootError::NotFound {
                    start: PathBuf::new(),
                }))
            })?;
        let keys = self
            .opened
            .device_keys()
            .cloned()
            .ok_or(Error::Migrate(CommandError::NotAdmin))?;
        Ok(Command {
            dir,
            data: self
                .data()
                .cloned()
                .ok_or(Error::Migrate(CommandError::NotAdmin))?,
            keys,
            from: options.from,
            now: time::now(),
            by: format!("nxs {}", env!("CARGO_PKG_VERSION")),
            around: surroundings(),
        })
    }
}

/// Where the report looks around the workspace: this process's home, data directory, `PATH` and
/// binary, or what a test set on this thread.
fn surroundings() -> Surroundings {
    #[cfg(feature = "test-support")]
    if let Some(around) = testing::AROUND.with(|a| a.borrow().clone()) {
        return around;
    }
    Surroundings::from_env()
}

/// What the tests of the crates above the seam set for `nxs migrate`.
#[cfg(feature = "test-support")]
pub mod testing {
    use std::cell::RefCell;

    use nexus_flow_migrate::report::probes::Surroundings;

    thread_local! {
        pub(super) static AROUND: RefCell<Option<Surroundings>> = const { RefCell::new(None) };
    }

    /// Makes `nxs migrate` on this thread look around the workspace in `around` instead of this
    /// process's home and `PATH`; `None` restores them.
    pub fn set_surroundings(around: Option<Surroundings>) {
        AROUND.with(|a| *a.borrow_mut() = around);
    }
}

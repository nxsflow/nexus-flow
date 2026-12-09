//! The repository's cross-cutting test gates, the ones whose subject is a whole surface rather
//! than one function: [`verb_seam`], the omission gate that holds a persona's CLI verb list against
//! the library seam an embedding app links (nexus-flow-6j6v.vtvs); [`actor_contract`], the detector
//! that pins what the public write entry points do with the `actor` they are handed (6j6v.d4dw);
//! and [`PinHome`], the one place a black-box invocation's `$HOME` is pinned, so that the
//! variables which out-vote a pinned home are pinned with it and the source gate beside it can be
//! absolute (6j6v.9bjv). The stale-multicall-binary gate left with v1's `nxs` (NXS-194).

/// The verb-seam omission gate (nexus-flow-6j6v.vtvs).
pub mod verb_seam;

/// The actor-contract detector (nexus-flow-6j6v.d4dw).
pub mod actor_contract;

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

/// The name of the variable itself, spelled ONCE for the whole repository.
///
/// Every other place says [`PinHome::pin_home`] instead, which is what lets
/// `every_pinned_home_pins_the_instance.rs` check a LITERAL — nothing in the tree hands this name
/// to a call that sets it — rather than judge, file by file, whether a call site remembered
/// enough. That gate names the two spellings it reads and the two it cannot; read it there rather
/// than assuming the check is exhaustive (review of PR #413, Test Quality #1).
const HOME_ENV: &str = "HOME";

/// What a pinned `$HOME` has to be pinned TOGETHER WITH — see [`PinHome`] for why each is here.
const CLEARED_WITH_HOME: &[&str] = &["XDG_CONFIG_HOME", "XDG_DATA_HOME", "NXS_SERVICE_INSTANCE"];

/// Point a black-box invocation's `$HOME` at a directory the test owns — and with it everything
/// ELSE that decides where the product looks.
///
/// Pinning `$HOME` alone does not do that, and what it misses is invisible on the machine where
/// the miss happens (nxf 6j6v.9bjv):
///
///   * **`XDG_CONFIG_HOME` / `XDG_DATA_HOME`** — on Linux `directories` answers from these BEFORE
///     `$HOME`, so a pinned home moves nothing while they stand. Nearly every suite that pins a
///     home already cleared them by hand; this is that line, kept in one place.
///   * **`NXS_SERVICE_INSTANCE`** — a machine can run several named services (nxf 6j6v.gd9p), and
///     the shell that starts a test run names one: this repo's own `.envrc` exports
///     `nexus-flow-dev`, deliberately, so that a development build here is not the only clock on
///     the machine. Every subprocess inherits it, and the resolution then reads
///     `<the pinned home>/.nexusflow-dev` — a directory the suite never wrote to. Nothing leaks
///     into the developer's real `~`: the test reads an EMPTY registry under its OWN home and
///     reports the miss as a failure. Ten tests across four binaries were red on the owner's
///     machine and green in CI for exactly this, CI being the one environment where the variable
///     is not set — a gate that is fail-open against the environment the variable was built for.
///
/// A suite whose SUBJECT is one of these sets it itself afterwards and wins; that is the intended
/// shape rather than a workaround.
pub trait PinHome {
    /// Set `$HOME` to `home` and clear every variable that could out-vote it.
    fn pin_home<P: AsRef<std::ffi::OsStr>>(&mut self, home: P) -> &mut Self;
}

impl PinHome for std::process::Command {
    fn pin_home<P: AsRef<std::ffi::OsStr>>(&mut self, home: P) -> &mut Self {
        self.env(HOME_ENV, home);
        for var in CLEARED_WITH_HOME {
            self.env_remove(var);
        }
        self
    }
}

/// A throwaway `$HOME` for a black-box invocation, so a suite does not reach the developer's real
/// `~` (nxf 6j6v.npf9). That stopped being a nicety the moment `nxs init` began
/// WRITING to `~/.nexusflow/workspaces.toml`: an unpinned suite rebuilds the 98 stale entries the
/// registry was once measured at, a few `TempDir`s per test run, and does it invisibly in CI —
/// where `$HOME` is a throwaway anyway.
///
/// One per test PROCESS, created on first use: a shared one would let two suites race on the same
/// `~/.nexusflow/workspaces.toml`, which is the accumulation the service registry's own history
/// records (98 stale entries written by tests that had nowhere else to reach).
///
/// A caller that needs its own — every suite that WRITES there and then reads it back — still sets
/// `HOME` itself afterwards and wins, exactly as it does for `NXC_TIMER`.
pub fn pinned_home() -> &'static Path {
    static HOME: OnceLock<PathBuf> = OnceLock::new();
    HOME.get_or_init(|| {
        let dir = profile_dir()
            .unwrap_or_else(std::env::temp_dir)
            .join("test-home")
            .join(std::process::id().to_string());
        // Best-effort: a HOME that could not be created is still better pointed at a path that
        // does not exist than at the developer's own.
        let _ = std::fs::create_dir_all(&dir);
        dir
    })
}

/// `target/<profile>`, derived from the running test binary (`target/<profile>/deps/<test>-<hash>`)
/// rather than reconstructed — so it follows `CARGO_TARGET_DIR`, `--release` and `--target <triple>`
/// for free.
fn profile_dir() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    exe.ancestors().nth(2).map(Path::to_path_buf)
}

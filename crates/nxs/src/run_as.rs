//! The member a command runs as (RFC 0001, "Reading and writing"): the session's member when
//! `NXS_SESSION` names a session, otherwise the device's. Every command that opens a member opens
//! it here, except `nxs sync` and `nxs session`, which read `NXS_SESSION` themselves.
//!
//! A session's database is opened from the environment, as `nxs sync` and `nxs session end` open
//! it, and never through the device: a session's machine, such as a cloud container, has no
//! device and no key store (NXS-230, NXS-313).
//!
//! A command that reaches the relay, such as `nxs member requests`, opens the member with
//! [`relayed_engine`]: a device signed in to manufakt.io then syncs through its stage's relay,
//! with a relay token from the stage's backend, as `nxs sync` does (NXS-516).

use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{DataDirError, Engine, Options};

use crate::block_on::block_on;
use crate::cmd::sync::device_engine;
use crate::error::CliError;
use crate::manufaktio::Host;

/// The variable that names the session a command runs as.
const NXS_SESSION: &str = "NXS_SESSION";

/// The engine of the member a command in `dir` runs as: the session `NXS_SESSION` names, from the
/// environment, or else the device's, with the data directory and keys `options` gives.
pub fn engine(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Engine, CliError> {
    if std::env::var_os(NXS_SESSION).is_some_and(|v| !v.is_empty()) {
        return Ok(block_on(Engine::open(dir))?);
    }
    Ok(block_on(Engine::open_with(dir, options()?))?)
}

/// [`engine`], for a command that reaches the relay: the device's engine syncs through the relay
/// function of the stage it signed in to, when it syncs through that stage's relay, with `host`
/// as the machine that function uses. A session's engine opens as [`engine`] opens it.
pub fn relayed_engine(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<Engine, CliError> {
    if std::env::var_os(NXS_SESSION).is_some_and(|v| !v.is_empty()) {
        return Ok(block_on(Engine::open(dir))?);
    }
    Ok(device_engine(dir, host, options()?)?.0)
}

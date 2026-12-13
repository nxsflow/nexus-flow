//! `nxs sign-out` (RFC 0001, "Sync", **Signing in to manufakt.io.**; NXS-408): revokes the
//! refresh token of the stage the device signed in to at the broker, where the broker can be
//! reached, removes it from the key store, and removes the sign-in from `device.toml`. The
//! device's database and account stay as they are. A device that is not signed in changes
//! nothing, and prints `stage: null`. Run as a session, it signs the session out instead (RFC
//! 0011, "Revocation"; NXS-457): its refresh token is revoked as `nexus-flow-agent`, and its
//! `sign-in.keys` and the `[manufaktio]` table of its `member.toml` go.

use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{clear_manufaktio, DataDirError, DeviceSettings, Error, Options};
use serde::Serialize;

use crate::error::{CliError, Kind};
use crate::manufaktio::broker;
use crate::manufaktio::Host;
use crate::output::Render;

/// What `nxs sign-out` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Serialize)]
pub struct SignedOut {
    /// The stage the device signed out of; `null` when it was signed in to none.
    stage: Option<String>,
}

impl Render for SignedOut {
    fn markdown(&self) -> String {
        match &self.stage {
            Some(stage) => format!(
                "- signed out of manufakt.io's {stage} stage; this device's account and database stay as they are\n- sign in again with `nxs sign-in`\n"
            ),
            None => "- this device was not signed in to manufakt.io; sign in with `nxs sign-in`\n"
                .to_owned(),
        }
    }
}

/// Runs `nxs sign-out` with `host`.
pub fn run(
    _dir: &Path,
    host: Arc<dyn Host>,
    options: impl FnOnce() -> Result<Options, DataDirError>,
) -> Result<SignedOut, CliError> {
    let options = options()?;
    if std::env::var_os("NXS_SESSION").is_some_and(|v| !v.is_empty()) {
        let stage = crate::cmd::sign_in_device::sign_out(host.as_ref(), &options)?;
        return Ok(SignedOut { stage });
    }
    let settings = DeviceSettings::read(&options.data).map_err(Error::from)?;
    let Some(manufaktio) = settings.manufaktio else {
        return Ok(SignedOut { stage: None });
    };
    let name = manufaktio.stage;
    let refresh = host.refresh_token(&name).map_err(key_store)?;
    if let (Some(stage), Some(refresh)) = (host.stage(&name), refresh) {
        if let Ok(endpoints) = broker::discover(&stage) {
            broker::revoke(&stage, &endpoints, &refresh);
        }
    }
    host.forget_refresh_token(&name).map_err(key_store)?;
    clear_manufaktio(&options)?;
    Ok(SignedOut { stage: Some(name) })
}

fn key_store(e: crate::manufaktio::KeyStoreError) -> CliError {
    CliError {
        kind: Kind::NoKeyStore,
        msg: e.to_string(),
    }
}

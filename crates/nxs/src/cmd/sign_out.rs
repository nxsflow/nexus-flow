//! `nxs sign-out` (RFC 0001, "Sync", **Signing in to manufakt.io.**; NXS-408): revokes the
//! refresh token of the stage the device signed in to at the broker, where the broker can be
//! reached, removes it from the key store, and removes the sign-in from `device.toml`. The
//! device's database and account stay as they are. A device that is not signed in changes
//! nothing, and prints `stage: null`. A key store that cannot give `nxs` the refresh token, or
//! refuses to remove it, does not stop it (NXS-576): it skips the revoke, says in one warning line
//! which key store item to remove, and still removes the sign-in from `device.toml`, so the next
//! `nxs sync` offers the setup again. Run as a session, it signs the session out instead (RFC
//! 0011, "Revocation"; NXS-457): its refresh token is revoked as `nexus-flow-agent`, and its
//! `sign-in.keys` and the `[manufaktio]` table of its `member.toml` go.

use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{clear_manufaktio, DataDirError, DeviceSettings, Error, Options};
use serde::Serialize;

use crate::error::CliError;
use crate::manufaktio::broker;
use crate::manufaktio::{Host, SignInItem, KEY_STORE_SERVICE};
use crate::output::{Format, Render};

/// What `nxs sign-out` prints (RFC 0001, "Public surfaces this RFC brings").
#[derive(Debug, Serialize)]
pub struct SignedOut {
    /// The stage the device signed out of; `null` when it was signed in to none.
    stage: Option<String>,
    /// What the key store kept from sign-out, which [`SignedOut::warnings`] says on stderr.
    #[serde(skip)]
    warning: Option<String>,
}

impl SignedOut {
    /// The warning a key store that kept the refresh token prints on stderr, in `format`.
    pub fn warnings(&self, format: Format) -> Vec<u8> {
        self.warning
            .iter()
            .map(|w| format.warning(w))
            .collect::<String>()
            .into_bytes()
    }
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
        return Ok(SignedOut {
            stage,
            warning: None,
        });
    }
    let settings = DeviceSettings::read(&options.data).map_err(Error::from)?;
    let Some(manufaktio) = settings.manufaktio else {
        return Ok(SignedOut {
            stage: None,
            warning: None,
        });
    };
    let name = manufaktio.stage;
    let item = SignInItem::of(&name, &options.data);
    let read = host.refresh_token(&item);
    if let (Some(stage), Ok(Some(refresh))) = (host.stage(&name), &read) {
        if let Ok(endpoints) = broker::discover(&stage) {
            broker::revoke(&stage, &endpoints, refresh);
        }
    }
    let forgot = host.forget_refresh_token(&item);
    let warning = match (read.is_ok(), forgot.is_ok()) {
        (true, true) => None,
        (revoked, _) => Some(kept(&item, revoked)),
    };
    clear_manufaktio(&options)?;
    Ok(SignedOut {
        stage: Some(name),
        warning,
    })
}

/// The one line that says the key store kept the refresh token in `item`, which `revoked` says
/// was revoked or not, and which item to remove.
fn kept(item: &SignInItem, revoked: bool) -> String {
    let what = match revoked {
        true => "was revoked but could not be removed from the key store",
        false => "could not be revoked, since the key store did not give it to nxs",
    };
    format!(
        "the sign-in's refresh token {what}: remove the key store item with service {KEY_STORE_SERVICE} and account {} yourself, in Keychain Access on a Mac",
        item.account()
    )
}

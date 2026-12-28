//! pm's side of a role session's sign-in on pm's grant (RFC 0011, "Role sessions sign in on pm's
//! grant"; NXS-463, on central-infra's CEN-75 and CEN-123):
//!
//! - `nxs sign-in --grant` prints `{stage, session, grant}`: the non-secret reference of pm's own
//!   grant, which pm hands the role session with its task;
//! - `nxs sign-in --confirm <user_code>` confirms the code the role session's `nxs sign-in
//!   --device --grant <id>` printed, and prints `{stage, session, state: "confirmed",
//!   session_name, session_id}`; the broker's cap of 20 session grants is `too_many_sessions`.
//!
//! Both run only as pm's session, signed in, with its own access token: a role session is refused
//! with `validation`, and a pm that is not signed in with `sign_in_required`. An access token the
//! broker does not take is renewed once through the session's serialized refresh, and tried again.

use std::sync::Arc;

use nexus_flow_facade::Options;
use serde::Serialize;

use crate::cmd::sign_in_device::{self, Session};
use crate::error::{CliError, Kind};
use crate::manufaktio::agents::{self, AgentsError};
use crate::manufaktio::session::SignInFile;
use crate::manufaktio::tokens::CallError;
use crate::manufaktio::{Host, Stage};
use crate::output::Render;

/// What `nxs sign-in --grant` prints.
#[derive(Debug, Serialize)]
pub struct Grant {
    stage: String,
    session: String,
    grant: String,
}

impl Render for Grant {
    fn markdown(&self) -> String {
        format!(
            "- pm's grant on manufakt.io's {} stage is `{}`\n- hand it to a role session, which runs `nxs sign-in --device --grant {}`\n",
            self.stage, self.grant, self.grant
        )
    }
}

/// What `nxs sign-in --confirm` prints.
#[derive(Debug, Serialize)]
pub struct Confirmed {
    stage: String,
    session: String,
    state: &'static str,
    session_name: String,
    session_id: String,
}

impl Render for Confirmed {
    fn markdown(&self) -> String {
        format!(
            "- pm confirmed `{}` on manufakt.io's {} stage, as session grant `{}`\n- the role session now runs `nxs sign-in --device --wait`\n",
            self.session_name, self.stage, self.session_id
        )
    }
}

/// Runs `nxs sign-in --grant` as pm's session.
pub fn grant(host: Arc<dyn Host>, options: Options) -> Result<Grant, CliError> {
    let (session, stage) = pm("--grant", host.as_ref(), &options)?;
    let granted = with_access(host.as_ref(), &session, &stage, |access| {
        agents::pm_grant(&stage, access)
    })?;
    Ok(Grant {
        stage: stage.name,
        session: session.id.to_string(),
        grant: granted.pm_grant,
    })
}

/// Runs `nxs sign-in --confirm <user_code>` as pm's session.
pub fn confirm(
    host: Arc<dyn Host>,
    options: Options,
    user_code: &str,
) -> Result<Confirmed, CliError> {
    let (session, stage) = pm("--confirm", host.as_ref(), &options)?;
    let confirmed = with_access(host.as_ref(), &session, &stage, |access| {
        agents::confirm(&stage, access, user_code)
    })?;
    Ok(Confirmed {
        stage: stage.name,
        session: session.id.to_string(),
        state: "confirmed",
        session_name: confirmed.session_name,
        session_id: confirmed.session_id,
    })
}

/// pm's session that `options` runs as, and the stage it is signed in to; `validation` in any
/// other session, `sign_in_required` when it is not signed in.
pub(crate) fn pm(
    flag: &str,
    host: &dyn Host,
    options: &Options,
) -> Result<(Session, Stage), CliError> {
    let session = sign_in_device::session(options)?;
    if !session.files.is_agent() {
        return Err(CliError {
            kind: Kind::Validation,
            msg: format!(
                "nxs sign-in {flag} runs as pm's session: a role session signs in with nxs sign-in --device --grant <id>, which pm confirms"
            ),
        });
    }
    let stage = match session.sign_in.read() {
        Ok(Some(SignInFile::SignedIn { stage, .. })) => host.stage(&stage),
        _ => None,
    };
    let Some(stage) = stage else {
        return Err(CliError {
            kind: Kind::SignInRequired,
            msg: "pm's session is not signed in to manufakt.io: run nxs sign-in --device, then nxs sign-in --device --wait".to_owned(),
        });
    };
    Ok((session, stage))
}

/// Calls `call` with pm's access token; once more with a renewed token when the broker did not
/// take it.
fn with_access<T>(
    host: &dyn Host,
    session: &Session,
    stage: &Stage,
    call: impl Fn(&str) -> Result<T, AgentsError>,
) -> Result<T, CliError> {
    let access = session
        .sign_in
        .access_token_of(host, &stage.name)
        .map_err(call_error)?;
    match call(&access) {
        Err(AgentsError::InvalidToken) => {}
        other => return other.map_err(agents_error),
    }
    let access = session
        .sign_in
        .refreshed(host, &stage.name, &access)
        .map_err(call_error)?;
    call(&access).map_err(|e| match e {
        AgentsError::InvalidToken => CliError {
            kind: Kind::SignInRequired,
            msg: "the broker did not take pm's access token after it was renewed (invalid_token): run nxs sign-in --device".to_owned(),
        },
        other => agents_error(other),
    })
}

fn call_error(e: CallError) -> CliError {
    match e {
        CallError::SignInRequired(why) => CliError {
            kind: Kind::SignInRequired,
            msg: why,
        },
        other => CliError {
            kind: Kind::Io,
            msg: other.to_string(),
        },
    }
}

/// The broker's refusal as `nxs` reports it: the cap is `too_many_sessions`, any other OAuth error
/// `forbidden`.
pub(crate) fn agents_error(e: AgentsError) -> CliError {
    match e {
        AgentsError::OAuth(error) if error == agents::SESSION_LIMIT => too_many(),
        AgentsError::OAuth(error) => CliError {
            kind: Kind::Forbidden,
            msg: format!("the broker refused ({error}): the code is unknown, ended, used, or asked under another pm's grant"),
        },
        other => CliError {
            kind: Kind::Io,
            msg: other.to_string(),
        },
    }
}

/// pm's grant holds the most session grants it may.
pub(crate) fn too_many() -> CliError {
    CliError {
        kind: Kind::TooManySessions,
        msg: format!(
            "pm's grant holds the {} session grants it may (session_limit_reached): end or remove a role session (nxs session end, nxs member remove) to free one",
            agents::CAP
        ),
    }
}

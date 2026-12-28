//! pm's side of a role session's sign-in on pm's grant (RFC 0011, "Role sessions sign in on pm's
//! grant"; NXS-463, on central-infra's CEN-75 and CEN-123):
//!
//! - `nxs sign-in --grant` prints `{stage, session, grant}`: the non-secret reference of pm's own
//!   grant, which pm hands the role session with its task;
//! - `nxs sign-in --confirm <user_code>` confirms the code the role session's `nxs sign-in
//!   --device --grant <id>` printed, and prints `{stage, session, state: "confirmed",
//!   session_name, session_id, member}`; the broker's cap of 20 session grants is
//!   `too_many_sessions`. With `--member <member>` it keeps the `session_id` for that member in
//!   pm's folder ([`crate::manufaktio::role_sessions`]); `member` is `null` without it.
//!
//! Both run only as pm's session, signed in, with its own access token: a role session is refused
//! with `validation`, and a pm that is not signed in with `sign_in_required`. An access token the
//! broker does not take is renewed once through the session's serialized refresh, and tried again.
//!
//! [`revoke_member`] and [`revoke_all`] end role sessions' grants under pm's (CEN-123), for `nxs
//! member remove` and pm's `nxs session end`: they try again after a 500, and a revocation that
//! still fails is reported, never fatal.

use std::sync::Arc;
use std::time::Duration;

use nexus_flow_facade::Options;
use serde::Serialize;

use crate::cmd::sign_in_device::{self, Session};
use crate::error::{CliError, Kind};
use crate::manufaktio::agents::{self, AgentsError, Revoke};
use crate::manufaktio::role_sessions::Pending;
use crate::manufaktio::session::{seconds, SignInFile};
use crate::manufaktio::tokens::CallError;
use crate::manufaktio::{Host, Stage};
use crate::output::Render;

/// How often a revocation is asked for, in all, when the broker fails (CEN-123: retry on 500).
const REVOKE_TRIES: u32 = 3;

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
    /// The member pm kept the session grant for; `null` without `--member`.
    member: Option<String>,
    /// Whether the grant is linked to a member, so `nxs member remove` revokes it; without
    /// `--member` it is kept pending by its session name.
    linked: bool,
}

impl Render for Confirmed {
    fn markdown(&self) -> String {
        format!(
            "- pm confirmed `{}` on manufakt.io's {} stage, as session grant `{}`\n- the role session now runs `nxs sign-in --device --wait`\n",
            self.session_name, self.stage, self.session_id
        ) + &match &self.member {
            Some(member) => format!("- linked to member `{member}`: nxs member remove revokes it\n"),
            None => "- not linked to a member: confirm the next code with --member <member id> once pm added the session, so nxs member remove revokes it\n".to_owned(),
        }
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
    member: Option<&str>,
) -> Result<Confirmed, CliError> {
    let (session, stage) = pm("--confirm", host.as_ref(), &options)?;
    let confirmed = with_access(host.as_ref(), &session, &stage, |access| {
        agents::confirm(&stage, access, user_code)
    })?;
    let kept = match member {
        Some(member) => session
            .sign_in
            .keep_role_session(member, &confirmed.session_id),
        None => session.sign_in.keep_pending_role_session(
            Pending {
                session_name: confirmed.session_name.clone(),
                session_id: confirmed.session_id.clone(),
                expires_at: confirmed.expires_at.as_ref().and_then(|v| v.as_u64()),
            },
            seconds(host.now()),
        ),
    };
    kept.map_err(|e| CliError {
        kind: Kind::Io,
        msg: format!("pm confirmed the code, but could not keep its session grant in role-sessions.toml: {e}"),
    })?;
    Ok(Confirmed {
        stage: stage.name,
        session: session.id.to_string(),
        state: "confirmed",
        session_name: confirmed.session_name,
        session_id: confirmed.session_id,
        member: member.map(str::to_owned),
        linked: member.is_some(),
    })
}

/// Revokes the session grant pm confirmed for `member`, when the command runs as that pm and it
/// holds one: `Some(true)` when the broker took it, and the grant is forgotten, `Some(false)` when
/// it failed after its tries; `None` when there was none to revoke.
pub fn revoke_member(host: &dyn Host, options: &Options, member: &str) -> Option<bool> {
    let (session, stage) = pm("", host, options).ok()?;
    let session_id = session.sign_in.role_session(member).ok().flatten()?;
    let revoked = retried(host, || {
        with_access(host, &session, &stage, |access| {
            agents::revoke(&stage, access, Revoke::Session(&session_id))
        })
    });
    if revoked {
        let _ = session.sign_in.forget_role_session(member);
    }
    Some(revoked)
}

/// pm's access token and stage, read before `nxs session end` removes pm's folder, for
/// [`PmToken::revoke_all`]; `None` outside pm's session and for a pm not signed in.
pub fn pm_token(host: &dyn Host, options: &Options) -> Option<PmToken> {
    let (session, stage) = pm("", host, options).ok()?;
    let access = session.sign_in.access_token_of(host, &stage.name).ok()?;
    Some(PmToken { stage, access })
}

/// pm's access token on its stage, held past its session folder.
pub struct PmToken {
    stage: Stage,
    access: String,
}

impl PmToken {
    /// Revokes every session grant under pm's (`all=true`); whether the broker took it.
    pub fn revoke_all(&self, host: &dyn Host) -> bool {
        retried(host, || {
            agents::revoke(&self.stage, &self.access, Revoke::All).map_err(agents_error)
        })
    }
}

/// Runs `revoke` until it succeeds, at most [`REVOKE_TRIES`] times, again only after a broker
/// that failed or could not be reached; whether it succeeded.
fn retried(host: &dyn Host, revoke: impl Fn() -> Result<u64, CliError>) -> bool {
    for tries in 1..=REVOKE_TRIES {
        match revoke() {
            Ok(_) => return true,
            Err(e) if e.kind == Kind::Io && tries < REVOKE_TRIES => {
                host.sleep(Duration::from_secs(u64::from(tries)));
            }
            Err(_) => return false,
        }
    }
    false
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
            msg: "pm must sign in again: the broker did not take pm's access token after it was renewed (invalid_token); run nxs sign-in --device, then nxs sign-in --device --wait".to_owned(),
        },
        other => agents_error(other),
    })
}

fn call_error(e: CallError) -> CliError {
    match e {
        CallError::SignInRequired(why) => CliError {
            kind: Kind::SignInRequired,
            msg: format!("pm must sign in again ({why}): run nxs sign-in --device, then nxs sign-in --device --wait"),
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

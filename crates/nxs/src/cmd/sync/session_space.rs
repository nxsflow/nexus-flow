//! The space of pm's session in a checkout whose `nexus-flow.toml` names none, once `nxs session
//! request-pairing` paired it on manufakt.io's page (RFC 0012, "What the session's `nxs sync`
//! does"; NXS-623): the session's spaces are caught up, the repository space of the checkout's
//! origin among them is taken, with no question, and `nexus-flow.toml` is written naming it, with
//! `[sync] stage`, the stage the session signed in to, and `[sync] account`, the account it joined,
//! as the device's find step writes them (NXS-605). A session creates no space: one that holds
//! none of the origin is `not_found`, and nothing is written.

use std::path::Path;
use std::sync::Arc;
use std::time::Duration;

use nexus_flow_facade::{Options, SessionSpace};

use super::space::Space;
use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::manufaktio::connect;
use crate::manufaktio::Host;

/// Finds the space of the checkout at or above `dir` among those the session `NXS_SESSION` names
/// holds, waiting at most `timeout` seconds, else [`connect::WAIT`], for them to catch up, and
/// writes `nexus-flow.toml` naming it. `None` for a session that holds no account yet, which is
/// not paired, and whose open of the checkout then fails as before.
pub fn found(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    timeout: Option<u64>,
) -> Result<Option<Space>, CliError> {
    let mut engine = super::session_engine_in(None, host, Some(options))?;
    if engine.account_identity().is_none() {
        return Ok(None);
    }
    let wait = timeout.map_or(connect::WAIT, Duration::from_secs);
    block_on(engine.all_caught_up(Some(wait)))?;
    let space = match block_on(engine.session_find_space(dir))? {
        SessionSpace::One(space) => space,
        SessionSpace::None => {
            return Err(CliError {
                kind: Kind::NotFound,
                msg: "this session holds no space of this repository's origin: manufakt.io's page adds it to one when nxs session request-pairing pairs it, then run nxs sync again".to_owned(),
            })
        }
        SessionSpace::Several(spaces) => {
            let named: Vec<String> = spaces.iter().map(ToString::to_string).collect();
            return Err(CliError {
                kind: Kind::Conflict,
                msg: format!(
                    "this session holds {} spaces of this repository's origin ({}), and nxs wrote no nexus-flow.toml: commit the one this repository works in from a device of your account, then run nxs sync again",
                    spaces.len(),
                    named.join(", ")
                ),
            });
        }
    };
    let stage = super::session_stage(host, options)?.map(|(_, _, stage)| stage.name);
    engine.session_join_space(dir, space, stage.as_deref())?;
    Ok(Some(Space {
        id: space.to_string(),
        how: "found",
    }))
}

//! The space of a checkout whose `nexus-flow.toml` names none, found or created once the device is
//! in the person's account (RFC 0012, "The space, found or created"; NXS-605): `nxs init` folds
//! into `nxs sync`. It runs at the end of the setup, and on every later `nxs sync` in such a
//! checkout. The account's spaces are brought in first, then the account's space of the
//! checkout's origin is joined, chosen in a menu when there are two or more, or else the space is
//! created in the account as `nxs init` creates it. A checkout whose origin matches only a
//! teammate's space stops with `conflict`, and nothing is created.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{
    init_with, write_repository_account, write_repository_stage, Engine, FoundSpace, Options,
    RepositoryAccount,
};
use serde::Serialize;

use super::lines::Lines;
use super::merge;
use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::manufaktio::connect;
use crate::manufaktio::Host;

/// The repository space the checkout works in from now on, as `setup.space` gives it (RFC 0012,
/// "The output").
#[derive(Debug, Clone, Serialize)]
pub struct Space {
    pub id: String,
    /// `named`, `found`, `created`, `moved` or `merged`.
    pub how: &'static str,
}

/// Finds or creates the space of the checkout at or above `dir`, on the device `options` names,
/// telling each step on `lines`; the menu's keys come from `stdin`. Gives the space and whether it
/// wrote `[sync] stage`; `None` when the person left the menu of spaces with Esc, with nothing
/// written.
pub fn find_or_create(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Option<(Space, bool)>, CliError> {
    lines.wait("Looking for this repository's space in your account");
    let (mut engine, token) = super::account_engine(host, options)?;
    block_on(engine.device_catch_up(Some(connect::WAIT)))
        .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
    drop(engine);
    let space = match block_on(Engine::device_find_space_with(dir, options.clone()))? {
        FoundSpace::Candidates(candidates) => {
            let question = "Which of your account's spaces is this repository's?";
            let Some(chosen) = merge::choose(candidates, question, stdin, lines)? else {
                return Ok(None);
            };
            block_on(Engine::device_join_space_with(
                dir,
                options.clone(),
                &chosen.space,
            ))?;
            lines.done(&format!(
                "Joined your account's space {}/{}",
                chosen.org, chosen.repo
            ));
            Space {
                id: chosen.space,
                how: "found",
            }
        }
        FoundSpace::Teammate(spaces) => return Err(teammate(&spaces)),
        FoundSpace::None => {
            let id = block_on(init_with(dir, options.clone()))?.space;
            let origin = block_on(Engine::open_with(dir, options.clone()))?;
            match block_on(origin.origin())? {
                Some(origin) => lines.done(&format!(
                    "Created the space {}/{} in your account",
                    origin.org, origin.repo
                )),
                None => {
                    let short: String = id.chars().take(8).collect();
                    lines.done(&format!("Created the space {short} in your account"));
                    lines.note("This checkout has no origin remote, so no other computer finds the space by it: they reach it through the committed nexus-flow.toml");
                }
            }
            Space { id, how: "created" }
        }
    };
    lines.note("nexus-flow.toml names it: commit it");
    let stage_written = match super::signed_in_stage(host, options)? {
        Some(stage) => write_repository_stage(dir, &stage.name)?,
        None => false,
    };
    match block_on(write_repository_account(dir, options.clone()))? {
        RepositoryAccount::Other => {
            return Err(CliError {
                kind: Kind::Conflict,
                msg: "nexus-flow.toml names another account than the one this device is in"
                    .to_owned(),
            })
        }
        RepositoryAccount::Written | RepositoryAccount::Same | RepositoryAccount::NoAccount => {}
    }
    Ok(Some((space, stage_written)))
}

/// The refusal when the checkout's origin matches only spaces another account created: nothing is
/// created, and the checkout gets `nexus-flow.toml` from the teammate who committed it (decided by
/// the owner, 2026-12-23, NXS-603).
fn teammate(spaces: &[nexus_flow_facade::MergeCandidate]) -> CliError {
    let named: Vec<String> = spaces
        .iter()
        .map(|s| {
            let short: String = s.space.chars().take(8).collect();
            format!("{}/{} ({short})", s.org, s.repo)
        })
        .collect();
    CliError {
        kind: Kind::Conflict,
        msg: format!(
            "this repository's origin matches only {}, which another account created, so nxs created no space: a checkout of a shared project gets nexus-flow.toml from the teammate who committed it; pull it, then run nxs sync again",
            named.join(", ")
        ),
    }
}

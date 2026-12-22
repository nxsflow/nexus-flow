//! The merge of a second copy of the project into the account's existing space, as the setup of
//! `nxs sync` runs it once the device paired beside its own account, and as the next `nxs sync`
//! runs it again (RFC 0012, "When a second copy of the project merges"; NXS-554): it brings the
//! account's spaces in, takes the space of the same origin, from a menu when two match, asks once
//! before anything is written, and copies the copy's objects into it. A fresh copy is not asked:
//! `nexus-flow.toml` names the account's space. A merge that stopped is carried on without a
//! question.

use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use nexus_flow_facade::{Engine, MergeCandidate, MergePlan, Merged, Options};
use serde::Serialize;

use super::lines::Lines;
use super::menu::Key;
use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::manufaktio::connect;
use crate::manufaktio::Host;

/// A copy merged into a space of the account, as `setup.merged` lists it (RFC 0012, "The
/// output"); every count 0 for a fresh copy.
#[derive(Debug, Clone, Serialize)]
pub struct MergedSpace {
    pub old: String,
    pub into: String,
    pub tickets: usize,
    pub decisions: usize,
    pub notes: usize,
    pub shared_keys: usize,
}

/// What became of the copy.
#[derive(Debug)]
pub enum Merge {
    /// It merged into the account's space, or a fresh copy names it.
    Done(MergedSpace),
    /// The account holds no space it may merge into.
    NoSpace,
    /// The person answered `n` or pressed Esc: nothing moved.
    Cancelled,
}

/// Once the device paired beside its own account, and at each later `nxs sync` until the copy is
/// merged: brings the account's spaces into its database, syncing through the relay of its stage,
/// so a space that reached the relay late is found, then merges the copy as [`decide`] does.
pub fn after_pairing(
    dir: &Path,
    host: &Arc<dyn Host>,
    options: &Options,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Merge, CliError> {
    // A merge that stopped is carried on off the network, and the repository refuses to open
    // until it is complete; there is nothing to catch up for it.
    if block_on(Engine::device_merge_unfinished_with(dir, options.clone()))?.is_none() {
        let (mut engine, token) = super::device_engine(dir, host, options.clone())?;
        block_on(engine.device_catch_up(Some(connect::WAIT)))
            .map_err(|e| super::with_relay_answer(e.into(), token.as_ref()))?;
    }
    decide(dir, options, stdin, lines)
}

/// Merges the copy `nexus-flow.toml` names into the account's space: carries on a merge of it
/// that stopped, or takes the space of the same origin, asks once, and copies; a fresh copy names
/// the account's space with no question. Without a terminal, a menu or the question stops with
/// `terminal_required`.
fn decide(
    dir: &Path,
    options: &Options,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Merge, CliError> {
    if let Some(into) = block_on(Engine::device_merge_unfinished_with(dir, options.clone()))? {
        lines.wait("Carrying on the merge into your account's space");
        let merged = block_on(Engine::device_merge_with(dir, options.clone(), &into))?;
        return Ok(Merge::Done(finished(
            &merged,
            &format!("space {into}"),
            lines,
        )));
    }
    let candidates = block_on(Engine::device_merge_candidates_with(dir, options.clone()))?;
    if candidates.is_empty() {
        return Ok(Merge::NoSpace);
    }
    let Some(into) = choose(candidates, stdin, lines)? else {
        return Ok(Merge::Cancelled);
    };
    let name = format!("{}/{}", into.org, into.repo);
    let plan = block_on(Engine::device_merge_plan_with(
        dir,
        options.clone(),
        &into.space,
    ))?;
    if plan.objects == 0 {
        block_on(Engine::device_use_space_with(
            dir,
            options.clone(),
            &into.space,
        ))?;
        lines.done(&format!("This copy uses your account's space {name}"));
        lines.note("nexus-flow.toml names the account's space: commit it");
        return Ok(Merge::Done(counted(&plan)));
    }
    lines.link(&format!("Your account already has the space {name}."));
    lines.link(&format!(
        "This copy holds {}, {} and {} of its own.",
        count(plan.tickets, "ticket"),
        count(plan.decisions, "decision"),
        count(plan.notes, "note"),
    ));
    match plan.shared_keys {
        0 => {}
        1 => lines.link("1 ticket key is also used there; both tickets keep it."),
        n => lines.link(&format!(
            "{n} ticket keys are also used there; both tickets keep them."
        )),
    }
    if !confirmed(&format!("Merge this copy into {name}? [Y/n]"), stdin, lines)? {
        return Ok(Merge::Cancelled);
    }
    lines.wait(&format!("Merging into {name}"));
    let merged = block_on(Engine::device_merge_with(dir, options.clone(), &into.space))?;
    Ok(Merge::Done(finished(&merged, &name, lines)))
}

/// The lines of a merge that completed into `name`.
fn finished(merged: &Merged, name: &str, lines: &mut Lines<'_>) -> MergedSpace {
    let plan = &merged.plan;
    lines.done(&format!(
        "This copy merged into {name}: {}, {}, {}",
        count(plan.tickets, "ticket"),
        count(plan.decisions, "decision"),
        count(plan.notes, "note"),
    ));
    lines.note("nexus-flow.toml names the account's space: commit it");
    counted(plan)
}

fn counted(plan: &MergePlan) -> MergedSpace {
    MergedSpace {
        old: plan.old.clone(),
        into: plan.into.clone(),
        tickets: plan.tickets,
        decisions: plan.decisions,
        notes: plan.notes,
        shared_keys: plan.shared_keys,
    }
}

/// `n` `thing`s, in the singular for one.
fn count(n: usize, thing: &str) -> String {
    match n {
        1 => format!("1 {thing}"),
        n => format!("{n} {thing}s"),
    }
}

/// The space to merge into: the one candidate, or the one the person takes in a menu driven by the
/// arrow keys; `None` when they press Esc.
fn choose(
    mut candidates: Vec<MergeCandidate>,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<Option<MergeCandidate>, CliError> {
    if candidates.len() == 1 {
        return Ok(candidates.pop());
    }
    if !lines.live() {
        return Err(terminal_required(
            "your account holds more than one space of this repository's origin, and choosing one needs a terminal",
        ));
    }
    let style = lines.style();
    let mut selected = 0;
    let mut drawn = 0;
    loop {
        let mut screen = vec![
            "Which space should this copy merge into?".to_owned(),
            String::new(),
        ];
        for (n, c) in candidates.iter().enumerate() {
            let mark = if n == selected { '\u{276f}' } else { ' ' };
            let short: String = c.space.chars().take(8).collect();
            let updated = c.updated.as_deref().unwrap_or("no change yet");
            screen.push(format!(
                "{mark} {}/{} {short} {} {updated}",
                c.org,
                c.repo,
                count(c.tickets, "ticket")
            ));
        }
        screen.push(String::new());
        screen.push(style.dim("\u{2191}\u{2193} to move, Enter to choose, Esc to cancel"));
        lines.redraw(drawn, &screen);
        drawn = screen.len();
        match lines.key(stdin) {
            Some(Key::Up) if selected > 0 => selected -= 1,
            Some(Key::Down) if selected + 1 < candidates.len() => selected += 1,
            Some(Key::Enter) => {
                lines.erase(drawn);
                return Ok(Some(candidates.swap_remove(selected)));
            }
            Some(Key::Esc | Key::Interrupt) | None => return Ok(None),
            Some(_) => {}
        }
    }
}

/// Asks `question` once: Enter or `y` answers yes, `n`, Esc or the end of the input no.
fn confirmed(
    question: &str,
    stdin: &mut dyn Read,
    lines: &mut Lines<'_>,
) -> Result<bool, CliError> {
    if !lines.live() {
        return Err(terminal_required(
            "merging this copy into your account's space needs your answer in a terminal",
        ));
    }
    lines.ask(question);
    loop {
        match lines.key(stdin) {
            Some(Key::Enter | Key::Char('y' | 'Y')) => {
                lines.answered("y");
                return Ok(true);
            }
            Some(Key::Char('n' | 'N') | Key::Esc | Key::Interrupt) | None => {
                lines.answered("n");
                return Ok(false);
            }
            Some(_) => {}
        }
    }
}

fn terminal_required(why: &str) -> CliError {
    CliError {
        kind: Kind::TerminalRequired,
        msg: format!("{why}: run nxs sync in a terminal, which asks once and changes nothing until you answer"),
    }
}

/// The refusal when the account holds no space this copy may merge into and the copy holds more
/// than `nxs init` wrote, so it is not moved either (RFC 0012, "The order of the setup").
pub fn no_space() -> CliError {
    CliError {
        kind: Kind::Conflict,
        msg: "your account holds no space of this repository's origin that this device may write, so nxs merged nothing: this machine is a device of your account, the account it held stays on it untouched, and nexus-flow.toml still names this copy's space".to_owned(),
    }
}

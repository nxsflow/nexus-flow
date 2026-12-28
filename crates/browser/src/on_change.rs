//! What `onChange(listener)` reports (RFC 0013, "The browser package", **Changes, without
//! polling.**): after each sync, `listener(spaceId, changed)` once per space whose data changed,
//! `changed` naming what did, any of [`CHANGES`]. The engine keeps a [`Snapshot`] of each space
//! it read, from the local copy, and [`changed`] compares the one before a sync with the one
//! after. The snapshot of a repository or coordination space holds its factory space's parts and
//! its proposals, so a change in the factory space is named under the space it belongs to, as
//! `factory`. A proposal's `stale` is part of the snapshot, so a changed rule also names
//! `proposals`. The first snapshot of a space names every kind.

use nexus_flow_facade::{DecisionFilter, DecisionIndexLine, Engine, Goal, GoalFilter, SpaceId};

use crate::factory::{factory_parts, factory_proposals, FactoryPart, FactoryProposal};
use crate::{failure, read_of, Board, Failure};

/// Every kind of change `onChange` names, in the order it names them.
pub const CHANGES: [&str; 5] = ["tickets", "goals", "decisions", "factory", "proposals"];

/// What a space held after a sync, as the reads answer it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    tickets: Board,
    goals: Vec<Goal>,
    decisions: Vec<DecisionIndexLine>,
    factory: Vec<FactoryPart>,
    proposals: Vec<FactoryProposal>,
}

/// The snapshot of the space `space`, from the local copy. A kind the space does not hold, such
/// as the goals of a repository space without a coordination space, is empty.
pub async fn snapshot(engine: &mut Engine, space: SpaceId) -> Result<Snapshot, Failure> {
    let tickets = read_of(engine, space).await.map_err(|e| failure(&e))?;
    let all = GoalFilter {
        all: true,
        ..GoalFilter::default()
    };
    let goals = engine.goals(&all).await.unwrap_or_default();
    let decisions = engine
        .decisions(&DecisionFilter::default())
        .await
        .unwrap_or_default();
    let factory = factory_parts(engine, space).await?;
    let proposals = factory_proposals(engine, space, None).await?;
    Ok(Snapshot {
        tickets,
        goals,
        decisions,
        factory,
        proposals,
    })
}

/// What differs between the snapshot `before` a sync, `None` for a space not read before, and
/// the one `after` it, in the order of [`CHANGES`].
pub fn changed(before: Option<&Snapshot>, after: &Snapshot) -> Vec<&'static str> {
    let Some(before) = before else {
        return CHANGES.to_vec();
    };
    let differs = [
        before.tickets != after.tickets,
        before.goals != after.goals,
        before.decisions != after.decisions,
        before.factory != after.factory,
        before.proposals != after.proposals,
    ];
    CHANGES
        .iter()
        .zip(differs)
        .filter(|(_, differs)| *differs)
        .map(|(kind, _)| *kind)
        .collect()
}

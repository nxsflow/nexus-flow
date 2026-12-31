//! What `onChange(listener)` reports (RFC 0013, "The browser package", **Changes, without
//! polling.**): after each sync, `listener(spaceId, changed)` once per space whose data changed,
//! `changed` naming what did, any of [`CHANGES`]. The engine keeps a [`Snapshot`] of each space
//! it read, from the local copy, and [`changed`] compares the one before a sync with the one
//! after. The snapshot of a repository or coordination space holds its factory space's parts and
//! its proposals, so a change in the factory space is named under the space it belongs to, as
//! `factory`. A proposal's `stale` is part of the snapshot, so a changed rule also names
//! `proposals`. The snapshot of a coordination space also holds every entry of the owner's board,
//! so a sync that changed the board names `board` (NXS-651; RFC 0014, "The browser package"), and
//! every request of every status, whose comment count and `statusAt` move with its thread, so a
//! sync that opened a request, changed its status or brought a comment names `requests` (NXS-676;
//! RFC 0009). The first snapshot of a space names every kind.

use nexus_flow_facade::{Engine, Request, SpaceId};

use crate::decisions::{decisions, DecisionItem};
use crate::factory::{factory_parts, factory_proposals, FactoryPart, FactoryProposal};
use crate::goals::{goals, Goal};
use crate::requests::every_request;
use crate::{board_of, failure, read_of, Board, BoardItem, BoardQuery, Failure};

/// Every kind of change `onChange` names, in the order it names them.
pub const CHANGES: [&str; 7] = [
    "tickets",
    "goals",
    "decisions",
    "factory",
    "proposals",
    "board",
    "requests",
];

/// What a space held after a sync, as the reads answer it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snapshot {
    tickets: Board,
    goals: Vec<Goal>,
    decisions: Vec<DecisionItem>,
    factory: Vec<FactoryPart>,
    proposals: Vec<FactoryProposal>,
    board: Vec<BoardItem>,
    requests: Vec<Request>,
}

/// The snapshot of the space `space`, from the local copy, as the reads answer it. A kind the
/// space does not hold, such as the goals of a repository space, is empty.
pub async fn snapshot(engine: &mut Engine, space: SpaceId) -> Result<Snapshot, Failure> {
    let tickets = read_of(engine, space).await.map_err(|e| failure(&e))?;
    let goals = goals(engine, space).await?;
    let decisions = decisions(engine, space, None).await?;
    let factory = factory_parts(engine, space).await?;
    let proposals = factory_proposals(engine, space, None).await?;
    let all = BoardQuery {
        all: true,
        ..BoardQuery::default()
    };
    let board = board_of(engine, space, &all, None)
        .await
        .map_err(|e| failure(&e))?;
    let requests = every_request(engine, space)
        .await
        .map_err(|e| failure(&e))?;
    Ok(Snapshot {
        tickets,
        goals,
        decisions,
        factory,
        proposals,
        board,
        requests,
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
        before.board != after.board,
        before.requests != after.requests,
    ];
    CHANGES
        .iter()
        .zip(differs)
        .filter(|(_, differs)| *differs)
        .map(|(kind, _)| *kind)
        .collect()
}

//! The decisions (RFC 0013, "The browser package"): `decisions(spaceId, filter?)`, the index as
//! `nxs decision list` gives it, and `decision(spaceId, handle)`, one decision in full as `nxs
//! decision show` gives it (RFC 0003, "Reading decisions"), each with its fields in camel case and
//! the author by tag and role, from the local copy. A space that holds no decisions answers an
//! empty list, and a handle no decision holds `null`.

use nexus_flow_facade::{
    Decision as Stored, DecisionError, DecisionFilter, DecisionIndexLine, DecisionKey, Engine,
    Error, Linked, SpaceId,
};
use serde::{Deserialize, Serialize};

use crate::{author, failure, Failure, Person};

/// What `decisions` selects: every decision when nothing is set; the filters combine.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct DecisionsFilter {
    /// Leave out the decisions another decision supersedes.
    pub current: Option<bool>,
    /// Only the decisions about this ticket, goal or request, by its label as written.
    pub ticket: Option<String>,
    /// Only the decisions with this topic.
    pub topic: Option<String>,
    /// Only the decisions made on or after this day, `YYYY-MM-DD`.
    pub since: Option<String>,
}

/// One line of the index.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DecisionItem {
    pub id: String,
    pub handle: String,
    pub date: String,
    /// The ticket part as written: `no ticket`, a list or a range.
    pub tickets: String,
    pub title: String,
    pub in_force: bool,
    /// `None` when it is not known.
    pub on_main: Option<bool>,
    pub superseded_by: Vec<Link>,
    /// Who decided, as written (NXS-680).
    pub decided_by: String,
    /// Why, as written (NXS-680).
    pub why: String,
}

/// One decision in full.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Decision {
    pub id: String,
    pub handle: String,
    pub date: String,
    pub tickets: String,
    pub subjects: Vec<Subject>,
    pub title: String,
    pub decided_by: String,
    pub why: String,
    pub instead_of: String,
    pub topics: Vec<String>,
    /// Markdown; empty when there is none.
    pub body: String,
    pub supersedes: Vec<Link>,
    pub superseded_by: Vec<Link>,
    pub in_force: bool,
    pub pr: Option<String>,
    pub on_main: Option<bool>,
    pub author: Person,
    pub edited: Option<bool>,
    pub deleted: bool,
}

/// A ticket, goal or request a decision is about.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Subject {
    pub label: String,
    /// `ticket`, `goal` or `request`.
    pub kind: &'static str,
    pub space: Option<String>,
    pub object: Option<String>,
    /// `ok`, `notAccessible` or `missing`; `None` without an object.
    pub status: Option<String>,
}

/// Another decision, by its object id and handle.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Link {
    pub id: String,
    pub handle: String,
}

/// What `decisions(spaceId, filter?)` answers: the index lines `filter` selects, oldest first.
pub async fn decisions(
    engine: &mut Engine,
    space: SpaceId,
    filter: Option<DecisionsFilter>,
) -> Result<Vec<DecisionItem>, Failure> {
    let filter = filter.unwrap_or_default();
    let filter = DecisionFilter {
        current: filter.current.unwrap_or(false),
        ticket: filter.ticket,
        topic: filter.topic,
        since: filter.since,
    };
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(lines) = held(engine.decisions(&filter).await)? else {
        return Ok(Vec::new());
    };
    Ok(lines.into_iter().map(item).collect())
}

/// What `decision(spaceId, handle)` answers: the decision `handle`, by handle or object id;
/// `None` when the space holds none.
pub async fn decision(
    engine: &mut Engine,
    space: SpaceId,
    handle: &str,
) -> Result<Option<Decision>, Failure> {
    engine.read_space(space).await.map_err(|e| failure(&e))?;
    let Some(found) = held(engine.decision(&DecisionKey::from(handle)).await)? else {
        return Ok(None);
    };
    let members = engine.members().await.map_err(|e| failure(&e))?;
    Ok(Some(full(found, &members)))
}

fn held<T>(read: Result<T, Error>) -> Result<Option<T>, Failure> {
    match read {
        Ok(value) => Ok(Some(value)),
        Err(Error::Decision(
            DecisionError::Unknown { .. }
            | DecisionError::NotHeld { .. }
            | DecisionError::WrongSpace(_),
        )) => Ok(None),
        Err(e) => Err(failure(&e)),
    }
}

fn links(list: Vec<Linked>) -> Vec<Link> {
    list.into_iter()
        .map(|l| Link {
            id: l.id,
            handle: l.handle,
        })
        .collect()
}

fn item(line: DecisionIndexLine) -> DecisionItem {
    DecisionItem {
        id: line.id,
        handle: line.handle,
        date: line.date,
        tickets: line.tickets,
        title: line.title,
        in_force: line.in_force,
        on_main: line.on_main,
        superseded_by: links(line.superseded_by),
        decided_by: line.decided_by,
        why: line.why,
    }
}

fn full(d: Stored, members: &[nexus_flow_facade::Member]) -> Decision {
    Decision {
        id: d.id,
        handle: d.handle,
        date: d.date,
        tickets: d.tickets,
        subjects: d
            .subjects
            .into_iter()
            .map(|s| Subject {
                label: s.label,
                kind: s.kind.as_str(),
                space: s.space,
                object: s.object,
                status: s.status,
            })
            .collect(),
        title: d.title,
        decided_by: d.decided_by,
        why: d.why,
        instead_of: d.instead_of,
        topics: d.topics,
        body: d.body,
        supersedes: links(d.supersedes),
        superseded_by: links(d.superseded_by),
        in_force: d.in_force,
        pr: d.pr,
        on_main: d.on_main,
        author: author(&d.author, members),
        edited: d.edited,
        deleted: d.deleted,
    }
}

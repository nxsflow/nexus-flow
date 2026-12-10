//! The move's write of a v1 memory's decision (RFC 0008, "Memories"). Once every memory op is
//! replayed, the move writes each memory that is not forgotten as one decision, in one change of
//! its own, through the move's write path: the decision with its topics and subjects, which then
//! take no write (RFC 0003, "Append-only"). The decision's `author` is the member that writes,
//! the migration member; `tickets` is `no ticket`.
//!
//! A memory's references to board items become one subject each: a v1 item the run moved is
//! named by its ticket's key and linked, deleted or not; an item that did not move is named by its
//! v1 id. The caller maps the memory (title, topics, date, handle); [`write`] refuses a decision
//! that RFC 0003 would not take, so nothing of it is written.

use std::fmt;

use nocentraldb::{MemberId, ObjectId, Value};

use super::replay::{find, repository, MovedTickets, ReplayError};
use crate::decisions::date::is_date;
use crate::opened::Opened;
use crate::tickets::keys::TICKETS;
use crate::write::WriteError;

const DECISION: &str = "decisionsDecision";
/// The decisions by handle.
const BY_HANDLE: &str = "byHandle";
const TOPIC: &str = "decisionsTopic";
const SUBJECT: &str = "decisionsSubject";
/// A title's longest length, in characters (RFC 0003, "Writing a decision").
const TITLE_MAX: usize = 200;
/// The ticket part of a moved memory's decision.
const NO_TICKET: &str = "no ticket";

/// A memory's decision, mapped by the caller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct MemoryDecision {
    pub handle: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    pub title: String,
    pub decided_by: String,
    pub why: String,
    pub instead_of: String,
    pub body: String,
    /// Lowercase tags, at least one.
    pub topics: Vec<String>,
    /// The v1 ids of the board items it refers to.
    pub refs: Vec<String>,
}

/// Why a memory's decision was not written. Nothing of it is written.
#[derive(Debug)]
pub enum MemoryDecisionError {
    /// The decision is not one RFC 0003 takes; the text says which rule it breaks.
    Invalid {
        handle: String,
        rule: &'static str,
    },
    Write(ReplayError),
}

impl fmt::Display for MemoryDecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MemoryDecisionError::Invalid { handle, rule } => {
                write!(f, "the moved memory's decision {handle} is refused: {rule}")
            }
            MemoryDecisionError::Write(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for MemoryDecisionError {}

impl From<ReplayError> for MemoryDecisionError {
    fn from(e: ReplayError) -> Self {
        MemoryDecisionError::Write(e)
    }
}

impl From<WriteError> for MemoryDecisionError {
    fn from(e: WriteError) -> Self {
        MemoryDecisionError::Write(e.into())
    }
}

impl From<nocentraldb::Error> for MemoryDecisionError {
    fn from(e: nocentraldb::Error) -> Self {
        MemoryDecisionError::Write(e.into())
    }
}

/// Writes `decision` into the repository space of `opened` as one change of the move, its
/// references resolved against the tickets the run wrote, `moved`, and returns its object id.
pub async fn write(
    opened: &Opened,
    moved: &MovedTickets,
    decision: &MemoryDecision,
) -> Result<String, MemoryDecisionError> {
    check(decision)?;
    let space = repository(opened)?;
    let mut subjects: Vec<(String, Option<ObjectId>)> = Vec::new();
    for v1_id in &decision.refs {
        let ticket = match moved.get(v1_id) {
            Some(id) => Some(id),
            None => find(opened, &space, v1_id).await?,
        };
        let key = match ticket {
            Some(id) => opened
                .get(&space, TICKETS, id)
                .await?
                .and_then(|t| t.get::<&str>("key").ok().flatten().map(str::to_owned)),
            None => None,
        };
        let subject = match (key, ticket) {
            (Some(key), Some(id)) => (key, Some(id)),
            _ => (v1_id.clone(), None),
        };
        if !subjects.contains(&subject) {
            subjects.push(subject);
        }
    }
    let author = me(opened).await?.to_string();
    let mut written = None;
    opened
        .write_as_move(&space, |w| {
            let id = w.create(
                DECISION,
                [
                    ("handle", Value::from(decision.handle.as_str())),
                    ("date", Value::from(decision.date.as_str())),
                    ("tickets", Value::from(NO_TICKET)),
                    ("title", Value::from(decision.title.as_str())),
                    ("decidedBy", Value::from(decision.decided_by.as_str())),
                    ("why", Value::from(decision.why.as_str())),
                    ("insteadOf", Value::from(decision.instead_of.as_str())),
                    ("body", Value::from(decision.body.as_str())),
                    ("author", Value::from(author.as_str())),
                ],
            )?;
            let date = || Value::from(decision.date.as_str());
            let mut topics: Vec<&String> = Vec::new();
            for topic in &decision.topics {
                if topics.contains(&topic) {
                    continue;
                }
                topics.push(topic);
                w.create(
                    TOPIC,
                    [
                        ("decision", Value::from(id)),
                        ("topic", Value::from(topic.as_str())),
                        ("date", date()),
                    ],
                )?;
            }
            for (label, ticket) in &subjects {
                let mut values = vec![
                    ("decision", Value::from(id)),
                    ("label", Value::from(label.as_str())),
                    ("date", date()),
                ];
                if let Some(ticket) = ticket {
                    values.push(("ticket", Value::from(*ticket)));
                }
                w.create(SUBJECT, values)?;
            }
            written = Some(id);
            Ok(())
        })
        .await?;
    Ok(written
        .expect("the decision is created in the change")
        .to_string())
}

/// Whether the space already holds `decision`: a decision with its handle, title and body. A memory's
/// decision has no migration record, so a run carried on asks this before it writes one.
pub async fn written(opened: &Opened, decision: &MemoryDecision) -> Result<bool, ReplayError> {
    let space = repository(opened)?;
    let found = opened
        .find(
            &space,
            DECISION,
            BY_HANDLE,
            vec![Value::from(decision.handle.as_str())],
        )
        .await?;
    for object in found {
        if object.get::<&str>("title")? == Some(decision.title.as_str())
            && object.get::<&str>("body")? == Some(decision.body.as_str())
        {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Refuses a decision RFC 0003 would not take: a title that is not one line of at most 200
/// characters, an empty field, no topic or one that is no lowercase tag, a date that is none.
fn check(decision: &MemoryDecision) -> Result<(), MemoryDecisionError> {
    let refuse = |rule| {
        Err(MemoryDecisionError::Invalid {
            handle: decision.handle.clone(),
            rule,
        })
    };
    let title = &decision.title;
    if title.trim().is_empty() || title.contains(['\n', '\r']) {
        return refuse("its title is not one line");
    }
    if title.chars().count() > TITLE_MAX {
        return refuse("its title is longer than 200 characters");
    }
    let required = [
        &decision.handle,
        &decision.decided_by,
        &decision.why,
        &decision.instead_of,
    ];
    if required.iter().any(|text| text.trim().is_empty()) {
        return refuse("a field it needs is empty");
    }
    if decision.topics.is_empty() || !decision.topics.iter().all(|t| is_topic(t)) {
        return refuse("it needs at least one topic, each a lowercase tag");
    }
    if !is_date(&decision.date) {
        return refuse("its date is not a calendar date");
    }
    Ok(())
}

/// A topic: a lowercase letter or digit, then lowercase letters, digits or `-`.
fn is_topic(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && bytes.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// This database's member in the repository space: the migration member, during a run.
async fn me(opened: &Opened) -> Result<MemberId, ReplayError> {
    let Some((_, Some(space))) = opened.spaces().first() else {
        return Err(ReplayError::NoSpace);
    };
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id)
        .ok_or(ReplayError::NoSpace)
}

#[cfg(test)]
mod tests;

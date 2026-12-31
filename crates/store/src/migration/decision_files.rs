//! The move's write of a decision file (RFC 0008, "The decision files"; RFC 0003, "Migration").
//! Each file of `factory/decisions/` is written as one change of the move: the decision with its
//! topics, subjects and supersessions, and the file's migration record, with `source` `file`, its
//! path as `origin` and `item`, and its git blob in `kind` (`decision-file:<blob>`). So a reader
//! never sees a decision without its record, and [`has_record`] tells a second run which files it
//! moved already.
//!
//! The caller maps the file (handle, date, ticket part, title, fields, body, the decisions it
//! supersedes); [`write`] refuses a decision that RFC 0003 would not take, so nothing of it is
//! written. The decision's `author` is the member that writes, the migration member during a run.
//! Its ticket part stays as the heading writes it in `tickets`, and each ticket it names, a range
//! expanded, is one subject, linked when it is the key of exactly one ticket of the space, as
//! `nxs decision add` links it. A file has no PR link.
//!
//! A superseded decision is found by its handle and title, so a moved memory that happens to share
//! its handle is not taken for it.

use std::fmt;

use nocentraldb::{MemberId, Object, ObjectId, Value};

use super::replay::{repository, ReplayError};
use crate::decisions::date::is_date;
use crate::decisions::labels::expand;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::{Key, BY_KEY, TICKETS};

const DECISION: &str = "decisionsDecision";
const TOPIC: &str = "decisionsTopic";
const SUBJECT: &str = "decisionsSubject";
const SUPERSESSION: &str = "decisionsSupersession";
const RECORDS: &str = "migrationRecord";
const BY_HANDLE: &str = "byHandle";
const BY_ORIGIN: &str = "byOrigin";
/// A title's longest length, in characters (RFC 0003, "Writing a decision").
const TITLE_MAX: usize = 200;
/// The ticket part of a heading that names no ticket.
const NO_TICKET: &str = "no ticket";

/// A decision file's decision, mapped by the caller.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FileDecision {
    /// The file's path in the repository, such as `factory/decisions/<name>.md`.
    pub path: String,
    /// The file's git blob id at the commit the move read.
    pub blob: String,
    pub handle: String,
    /// `YYYY-MM-DD`.
    pub date: String,
    /// The heading's ticket part, as written.
    pub tickets: String,
    pub title: String,
    pub decided_by: String,
    pub why: String,
    pub instead_of: String,
    pub body: String,
    /// Lowercase tags, at least one.
    pub topics: Vec<String>,
    /// The decisions it supersedes, each by its handle and title.
    pub supersedes: Vec<(String, String)>,
}

/// Why a file's decision was not written. Nothing of it is written.
#[derive(Debug)]
pub enum FileDecisionError {
    /// The decision is not one RFC 0003 takes; the text says which rule it breaks.
    Invalid {
        path: String,
        rule: &'static str,
    },
    /// A decision it supersedes is not in the space.
    SupersededMissing {
        path: String,
        handle: String,
    },
    Write(ReplayError),
}

impl fmt::Display for FileDecisionError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            FileDecisionError::Invalid { path, rule } => {
                write!(f, "the decision file {path} is refused: {rule}")
            }
            FileDecisionError::SupersededMissing { path, handle } => write!(
                f,
                "the decision file {path} supersedes {handle}, which the space does not hold"
            ),
            FileDecisionError::Write(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for FileDecisionError {}

impl From<ReplayError> for FileDecisionError {
    fn from(e: ReplayError) -> Self {
        FileDecisionError::Write(e)
    }
}

impl From<crate::write::WriteError> for FileDecisionError {
    fn from(e: crate::write::WriteError) -> Self {
        FileDecisionError::Write(e.into())
    }
}

impl From<nocentraldb::Error> for FileDecisionError {
    fn from(e: nocentraldb::Error) -> Self {
        FileDecisionError::Write(e.into())
    }
}

/// Whether a run has moved the file at `path` already: the space holds a record with it as
/// `origin`.
pub async fn has_record(opened: &Opened, path: &str) -> Result<bool, ReplayError> {
    let space = repository(opened)?;
    let found = opened
        .find(&space, RECORDS, BY_ORIGIN, vec![Value::from(path)])
        .await?;
    Ok(!found.is_empty())
}

/// Whether the space holds a decision with the handle `handle` and the title `title`: the one a
/// decision file was moved as (RFC 0008, "Verifying").
pub async fn holds(opened: &Opened, handle: &str, title: &str) -> Result<bool, ReplayError> {
    let space = repository(opened)?;
    let found = opened
        .find(&space, DECISION, BY_HANDLE, vec![Value::from(handle)])
        .await?;
    for object in found {
        if object.get::<&str>("title")? == Some(title) {
            return Ok(true);
        }
    }
    Ok(false)
}

/// Writes `decision` into the repository space of `opened` as one change of the move, with the
/// file's migration record at `position` of the run `run`; returns the decision's object id.
pub async fn write(
    opened: &Opened,
    run: &str,
    position: i64,
    decision: &FileDecision,
) -> Result<String, FileDecisionError> {
    let run: ObjectId = run.parse().map_err(|_| ReplayError::UnknownItem {
        v1_id: run.to_owned(),
    })?;
    write_decision(opened, decision, Some((run, position))).await
}

/// Writes `decision` into the repository space of `opened` as an ordinary change of the member
/// that writes, with no migration record: `nxs factory import` (RFC 0013, "Migration"), which
/// finds a file it imported already by its handle ([`holds_handle`]). Returns its object id.
pub async fn write_imported(
    opened: &Opened,
    decision: &FileDecision,
) -> Result<String, FileDecisionError> {
    write_decision(opened, decision, None).await
}

/// Refuses `decision` as [`write`] would, writing nothing.
pub fn vet(decision: &FileDecision) -> Result<(), FileDecisionError> {
    check(decision).map(|_| ())
}

/// Whether the space holds a decision with the handle `handle`, whatever its title: one a file of
/// that name was imported or moved as.
pub async fn holds_handle(opened: &Opened, handle: &str) -> Result<bool, ReplayError> {
    let space = repository(opened)?;
    let found = opened
        .find(&space, DECISION, BY_HANDLE, vec![Value::from(handle)])
        .await?;
    Ok(!found.is_empty())
}

/// [`write`] with the record of the run and position in `record`, as a change of the move; without
/// one, [`write_imported`].
async fn write_decision(
    opened: &Opened,
    decision: &FileDecision,
    record: Option<(ObjectId, i64)>,
) -> Result<String, FileDecisionError> {
    let subjects = check(decision)?;
    let space = repository(opened)?;
    let mut superseded = Vec::new();
    for (handle, title) in &decision.supersedes {
        let id = older(opened, &space, handle, title).await?.ok_or_else(|| {
            FileDecisionError::SupersededMissing {
                path: decision.path.clone(),
                handle: handle.clone(),
            }
        })?;
        if !superseded.contains(&id) {
            superseded.push(id);
        }
    }
    let mut linked = Vec::with_capacity(subjects.len());
    for label in &subjects {
        linked.push(ticket(opened, &space, label).await?);
    }
    let author = me(opened).await?.to_string();
    let mut written = None;
    let create = |w: &mut crate::write::Write<'_, '_>| {
        let id = w.create(
            DECISION,
            [
                ("handle", Value::from(decision.handle.as_str())),
                ("date", Value::from(decision.date.as_str())),
                ("tickets", Value::from(decision.tickets.as_str())),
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
        for (label, ticket) in subjects.iter().zip(&linked) {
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
        for older in &superseded {
            w.create(
                SUPERSESSION,
                [
                    ("decision", Value::from(id)),
                    ("supersedes", Value::from(*older)),
                    ("date", date()),
                ],
            )?;
        }
        let Some((run, position)) = record else {
            written = Some(id);
            return Ok(());
        };
        w.create(
            RECORDS,
            [
                ("run", Value::from(run)),
                ("source", Value::from("file")),
                ("origin", Value::from(decision.path.as_str())),
                ("position", Value::from(position)),
                (
                    "kind",
                    Value::from(format!("decision-file:{}", decision.blob).as_str()),
                ),
                ("item", Value::from(decision.path.as_str())),
                ("outcome", Value::from("applied")),
            ],
        )?;
        written = Some(id);
        Ok(())
    };
    match record {
        Some(_) => opened.write_as_move(&space, create).await?,
        None => opened.write(&space, create).await?,
    };
    Ok(written
        .expect("the decision is created in the change")
        .to_string())
}

/// Refuses a decision RFC 0003 would not take: a title that is not one line of at most 200
/// characters, an empty field, no topic or one that is no lowercase tag, a date that is none, a
/// ticket part that names no tickets. Returns the tickets it names, each once, ranges expanded.
fn check(decision: &FileDecision) -> Result<Vec<String>, FileDecisionError> {
    let refuse = |rule| FileDecisionError::Invalid {
        path: decision.path.clone(),
        rule,
    };
    let title = &decision.title;
    if title.trim().is_empty() || title.contains(['\n', '\r']) {
        return Err(refuse("its title is not one line"));
    }
    if title.chars().count() > TITLE_MAX {
        return Err(refuse("its title is longer than 200 characters"));
    }
    let required = [
        &decision.handle,
        &decision.decided_by,
        &decision.why,
        &decision.instead_of,
        &decision.blob,
    ];
    if required.iter().any(|text| text.trim().is_empty()) {
        return Err(refuse("a field it needs is empty"));
    }
    if decision.topics.is_empty() || !decision.topics.iter().all(|t| is_topic(t)) {
        return Err(refuse("it needs at least one topic, each a lowercase tag"));
    }
    if !is_date(&decision.date) {
        return Err(refuse("its date is not a calendar date"));
    }
    let mut subjects: Vec<String> = Vec::new();
    if decision.tickets != NO_TICKET {
        for label in decision.tickets.split(',').map(str::trim) {
            let ids = expand(label)
                .map_err(|_| refuse("its heading's ticket part names no ticket ids"))?;
            for id in ids {
                if !subjects.contains(&id) {
                    subjects.push(id);
                }
            }
        }
    }
    Ok(subjects)
}

/// A topic: a lowercase letter or digit, then lowercase letters, digits or `-`.
fn is_topic(text: &str) -> bool {
    let mut bytes = text.bytes();
    bytes
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && bytes.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == b'-')
}

/// The decision of `space` with the handle `handle` and the title `title`, not deleted.
async fn older(
    opened: &Opened,
    space: &SpaceId,
    handle: &str,
    title: &str,
) -> Result<Option<ObjectId>, FileDecisionError> {
    let found = opened
        .find(space, DECISION, BY_HANDLE, vec![Value::from(handle)])
        .await?;
    for object in &found {
        if !object.deleted() && object.get::<&str>("title")? == Some(title) {
            return Ok(Some(object.id()));
        }
    }
    Ok(None)
}

/// The ticket of `space` the label names: the one ticket that holds it as its key, or `None` when
/// the label is no key, or no ticket or several hold it.
async fn ticket(
    opened: &Opened,
    space: &SpaceId,
    label: &str,
) -> Result<Option<ObjectId>, FileDecisionError> {
    if label.parse::<Key>().is_err() {
        return Ok(None);
    }
    let holders: Vec<ObjectId> = opened
        .find(space, TICKETS, BY_KEY, vec![Value::from(label)])
        .await?
        .iter()
        .filter(|ticket| !ticket.deleted())
        .map(Object::id)
        .collect();
    Ok(match holders.as_slice() {
        [one] => Some(*one),
        _ => None,
    })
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

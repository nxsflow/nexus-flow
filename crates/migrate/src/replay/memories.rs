//! The replay of v1's memory ops (RFC 0008, "Memories"). A decision takes no write after the
//! change that creates it (RFC 0003, "Append-only"), so a memory cannot follow its ops change by
//! change as a ticket does. [`MemoryReplay::replay`] folds each memory op with v1's own reducer
//! and writes it as a change that holds only its migration record: `applied` when it changed what
//! v1's view holds for the memory, `noEffect` when it did not, such as a write that lost to a
//! concurrent one, or v1's own migration mark, which folds into no memory.
//!
//! Once every op is replayed, [`MemoryReplay::finish`] writes each memory that is not forgotten
//! as one decision, in a change of its own, oldest memory first, by NEX-21's mapping as RFC 0003
//! ("Migration") and RFC 0008 ("Memories") write it:
//!
//! - the introduction is the `title`; a memory with none takes the first line of its body, cut to
//!   200 characters on a word boundary;
//! - the body is the `body`; the day of the memory's last write in v1, its `updated`, the `date`;
//!   its author the `decidedBy`; `tickets` is `no ticket`; `why` and `insteadOf` read "carried
//!   over from memory";
//! - the key is a topic, lower-cased with its runs of letters and digits joined by `-`, and so is
//!   the category, unless it is v1's default `unsorted`; the handle is
//!   `<date>-no-ticket-<key as a slug>`;
//! - each reference to a board item is a subject, named by the moved ticket's key, or by the v1
//!   id of an item that did not move.
//!
//! Scope and reading position have no place in a decision and stay in the migration records.
//!
//! A memory forgotten at the time of the move becomes no decision (NEX-80); its ops keep their
//! records, and `finish` reports it as `forgotten_memory`, with its key, its last introduction and
//! body, and when it was forgotten. A memory forgotten and then restored is not forgotten.

use std::collections::HashMap;

use nexus_flow_store::decisions::date::{is_date, today};
use nexus_flow_store::migration::memories::{self, MemoryDecision, MemoryDecisionError};
use nexus_flow_store::migration::replay::{self, MovedTickets, Outcome, ReplayError, Replayed};
use nexus_flow_store::opened::Opened;
use nexus_memory::model::{MemoryRow, CATEGORY_UNSORTED, DOMAIN_FACT};
use nexus_memory::store::MemoryStore;

use super::record::{record, v1_op};
use crate::v1_reader::V1Op;

/// What a moved memory's decision gives as its `why` and `insteadOf`.
const CARRIED_OVER: &str = "carried over from memory";
/// A title's longest length, in characters (RFC 0003, "Writing a decision").
const TITLE_MAX: usize = 200;
/// The topic and slug of a key that has no letter or digit.
const NO_WORD: &str = "memory";
/// The site of the in-memory store. It emits nothing, so its site is never written to an op.
const FOLD_SITE: i64 = 0;

/// Why a memory op or a memory's decision could not be written. Nothing of it is written.
#[derive(Debug)]
pub enum MemoryError {
    /// The store refused or failed the write of an op's record.
    Write(ReplayError),
    /// The store refused or failed the write of a memory's decision.
    Decision(MemoryDecisionError),
}

impl std::fmt::Display for MemoryError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MemoryError::Write(e) => e.fmt(f),
            MemoryError::Decision(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for MemoryError {}

impl From<ReplayError> for MemoryError {
    fn from(e: ReplayError) -> Self {
        MemoryError::Write(e)
    }
}

impl From<MemoryDecisionError> for MemoryError {
    fn from(e: MemoryDecisionError) -> Self {
        MemoryError::Decision(e)
    }
}

/// What [`MemoryReplay::finish`] moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moved {
    /// The keys of the memories written as decisions, in the order they were written.
    pub decisions: Vec<String>,
    /// The memories forgotten at the time of the move, oldest first: the run report's
    /// `forgotten_memory` entries (RFC 0008, "The report").
    pub forgotten: Vec<ForgottenMemory>,
}

/// A memory forgotten at the time of the move, which becomes no decision.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ForgottenMemory {
    pub key: String,
    /// Its last introduction, if it had one.
    pub introduction: Option<String>,
    /// The last body v1's view held for it before it was forgotten.
    pub body: String,
    /// When it was forgotten: the wall clock of the forget that won.
    pub forgotten_at: String,
}

/// The replay of one run's memory ops.
pub struct MemoryReplay {
    run: String,
    fold: MemoryStore,
    /// The memory keys, in the order of their first op.
    keys: Vec<String>,
    /// The last body v1's view held for each memory while it was remembered.
    bodies: HashMap<String, String>,
    /// Record-only changes name no ticket.
    none: MovedTickets,
}

impl MemoryReplay {
    /// The replay of the run whose object id is `run`, before its first op.
    pub fn new(run: &str) -> MemoryReplay {
        MemoryReplay {
            run: run.to_owned(),
            fold: MemoryStore::open_in_memory(FOLD_SITE),
            keys: Vec::new(),
            bodies: HashMap::new(),
            none: MovedTickets::default(),
        }
    }

    /// Replays `op`, the op at `position` in v1's order, as one change of the repository space of
    /// `opened` that writes its migration record, and returns what the move did with it. An op
    /// that is not memory's returns `None`.
    pub async fn replay(
        &mut self,
        opened: &Opened,
        op: &V1Op,
        position: i64,
    ) -> Result<Option<Outcome>, MemoryError> {
        self.step(Some(opened), op, position).await
    }

    /// Folds `op`, an op the stopped run this one carries on already wrote, without writing it
    /// (RFC 0008, "A second run, and a run that stopped").
    pub async fn rebuild(&mut self, op: &V1Op, position: i64) -> Result<(), MemoryError> {
        self.step(None, op, position).await.map(|_| ())
    }

    /// Folds `op`, the op at `position` in v1's order, and returns what the move would do with
    /// it, writing nothing (`nxs migrate --check`). An op that is not memory's returns `None`.
    pub async fn fold(&mut self, op: &V1Op, position: i64) -> Result<Option<Outcome>, MemoryError> {
        self.step(None, op, position).await
    }

    async fn step(
        &mut self,
        opened: Option<&Opened>,
        op: &V1Op,
        position: i64,
    ) -> Result<Option<Outcome>, MemoryError> {
        if op.domain != DOMAIN_FACT {
            return Ok(None);
        }
        let key = op.target_id.as_str();
        let before = self.row(key);
        self.fold.apply(&[v1_op(op)]);
        let after = self.row(key);
        let outcome = if after == before {
            Outcome::NoEffect
        } else {
            Outcome::Applied
        };
        let replayed = Replayed {
            record: record(&self.run, op, position, None, outcome),
            ticket: None,
            changes: Vec::new(),
            notes: Vec::new(),
        };
        if let Some(opened) = opened {
            replay::write(opened, &mut self.none, replayed).await?;
        }
        if !self.keys.iter().any(|k| k == key) {
            self.keys.push(key.to_owned());
        }
        if let Some(MemoryRow {
            active: true,
            body: Some(body),
            ..
        }) = after
        {
            self.bodies.insert(key.to_owned(), body);
        }
        Ok(Some(outcome))
    }

    /// Writes each memory that is not forgotten as one decision, oldest first, its references
    /// resolved against `tickets`, the tickets the run wrote. A decision the space already holds,
    /// written before the run stopped, is not written again.
    pub async fn finish(
        &self,
        opened: &Opened,
        tickets: &MovedTickets,
    ) -> Result<Moved, MemoryError> {
        let moved = self.planned();
        for key in &moved.decisions {
            let Some(row) = self.row(key) else {
                continue;
            };
            let decision = decision(&row);
            if !memories::written(opened, &decision).await? {
                memories::write(opened, tickets, &decision).await?;
            }
        }
        Ok(moved)
    }

    /// What [`finish`](Self::finish) writes, writing nothing: the keys of the memories that
    /// become decisions, oldest first, and the memories forgotten at the time of the move.
    pub fn planned(&self) -> Moved {
        let mut moved = Moved::default();
        for key in &self.keys {
            let Some(row) = self.row(key) else {
                continue;
            };
            if !row.active {
                if let Some(body) = self.bodies.get(key) {
                    moved.forgotten.push(ForgottenMemory {
                        key: key.clone(),
                        introduction: row.introduction,
                        body: body.clone(),
                        forgotten_at: row.updated,
                    });
                }
                continue;
            }
            moved.decisions.push(key.clone());
        }
        moved
    }

    /// The decision of every memory the replay folded, oldest first, with whether it is forgotten,
    /// in which case no decision is written for it: what verifying looks for in the space.
    pub fn decisions(&self) -> Vec<(String, MemoryDecision, bool)> {
        self.keys
            .iter()
            .filter_map(|key| {
                let row = self.row(key)?;
                Some((key.clone(), decision(&row), !row.active))
            })
            .collect()
    }

    /// What v1's view holds for the memory `key`, forgotten or not.
    fn row(&self, key: &str) -> Option<MemoryRow> {
        self.fold.get(key).ok().flatten()
    }
}

/// The decision of the memory `row`, by NEX-21's mapping.
fn decision(row: &MemoryRow) -> MemoryDecision {
    let body = row.body.clone().unwrap_or_default();
    let key = topic(&row.key).unwrap_or_else(|| NO_WORD.to_owned());
    let date = row
        .updated
        .get(..10)
        .filter(|day| is_date(day))
        .map_or_else(today, str::to_owned);
    let mut topics = vec![key.clone()];
    if row.category != CATEGORY_UNSORTED {
        topics.extend(topic(&row.category));
    }
    let decided_by = match row.author.trim() {
        "" => "an unnamed v1 author".to_owned(),
        author => author.to_owned(),
    };
    MemoryDecision {
        handle: format!("{date}-no-ticket-{key}"),
        title: title(row.introduction.as_deref(), &body, &row.key),
        date,
        decided_by,
        why: CARRIED_OVER.to_owned(),
        instead_of: CARRIED_OVER.to_owned(),
        body,
        topics,
        refs: row.refs.clone(),
    }
}

/// `text` as a topic: lower-cased, its runs of ASCII letters and digits joined by `-`; `None`
/// when it has none.
pub fn topic(text: &str) -> Option<String> {
    let words: Vec<String> = text
        .split(|c: char| !c.is_ascii_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_ascii_lowercase)
        .collect();
    (!words.is_empty()).then(|| words.join("-"))
}

/// A moved memory's title: its introduction, else the first line of its body, else its key,
/// each as one line cut to 200 characters on a word boundary.
pub fn title(introduction: Option<&str>, body: &str, key: &str) -> String {
    [introduction.unwrap_or_default(), body, key]
        .into_iter()
        .find_map(|text| text.lines().map(str::trim).find(|line| !line.is_empty()))
        .map(cut)
        .unwrap_or_default()
}

/// `line` cut to at most 200 characters, at the last word boundary within them; a first word
/// longer than that is cut inside it.
fn cut(line: &str) -> String {
    if line.chars().count() <= TITLE_MAX {
        return line.to_owned();
    }
    let head: String = line.chars().take(TITLE_MAX).collect();
    if line.chars().nth(TITLE_MAX).is_some_and(char::is_whitespace) {
        return head.trim_end().to_owned();
    }
    match head.rfind(char::is_whitespace) {
        Some(at) if !head[..at].trim_end().is_empty() => head[..at].trim_end().to_owned(),
        _ => head,
    }
}

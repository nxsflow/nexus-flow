//! Reading decisions (RFC 0003, "Reading decisions"): [`list`] gives the index lines of the
//! decisions a filter selects, [`list_full`] the same decisions in full, and [`show`] one decision
//! by handle or object id.
//!
//! A list reads through the index of the narrowest filter given: `decisionsSubject.byLabel` for
//! `ticket`, then `decisionsTopic.byTopic` for `topic`, then `decisionsDecision.byDate`. The other
//! filters apply to what it found, in memory; `topic` beside `ticket` is checked against the
//! decisions `byTopic` finds. The decisions print oldest first, the same day by handle, and by
//! object id where two share a handle.
//!
//! Every supersession is read once through `byDate`, whatever the filters, so "superseded by",
//! "in force" and `supersedes` are computed over every decision. A decision's topics are read
//! through `decisionsTopic.byDecision`, in alphabetical order, since the store keeps no order
//! among them; its subjects through `decisionsSubject.byDecision`, those its `tickets` names
//! first, in their order, then the rest by label.

use std::collections::{BTreeMap, BTreeSet};

use nocentraldb::{Object, ObjectId, Value};

use super::add::{by_handle, repository};
use super::date::is_date;
use super::derived::{on_main, text};
use super::labels::expand;
use super::{
    Decision, DecisionError, DecisionFilter, DecisionIndexLine, DecisionKey, Linked, Subject,
    SubjectKind,
};
use crate::derived::on_main::Main;
use crate::id::SpaceId;
use crate::opened::Opened;

const DECISION: &str = "decisionsDecision";
const TOPIC: &str = "decisionsTopic";
const SUBJECT: &str = "decisionsSubject";
const SUPERSESSION: &str = "decisionsSupersession";
const TICKET: &str = "ticketsTicket";

/// The index lines of the decisions `filter` selects, oldest first.
pub async fn list(
    opened: &Opened,
    filter: &DecisionFilter,
) -> Result<Vec<DecisionIndexLine>, DecisionError> {
    let reader = Reader::new(opened).await?;
    let mut lines = Vec::new();
    for object in reader.select(filter).await? {
        lines.push(reader.line(&object).await?);
    }
    Ok(lines)
}

/// The decisions `filter` selects, in full, oldest first.
pub async fn list_full(
    opened: &Opened,
    filter: &DecisionFilter,
) -> Result<Vec<Decision>, DecisionError> {
    let reader = Reader::new(opened).await?;
    let mut full = Vec::new();
    for object in reader.select(filter).await? {
        full.push(reader.full(&object).await?);
    }
    Ok(full)
}

/// The decision `key` names, in full. A handle that names several decisions is refused with
/// their object ids.
pub async fn show(opened: &Opened, key: &DecisionKey) -> Result<Decision, DecisionError> {
    let reader = Reader::new(opened).await?;
    let object = match key {
        DecisionKey::Id(id) => {
            let unknown = || DecisionError::Unknown { key: id.clone() };
            let id = id.parse::<ObjectId>().map_err(|_| unknown())?;
            opened
                .get(&reader.space, DECISION, id)
                .await?
                .ok_or_else(unknown)?
        }
        DecisionKey::Handle(handle) => {
            let mut matches = by_handle(opened, &reader.space, handle).await?;
            match matches.len() {
                0 => {
                    return Err(DecisionError::Unknown {
                        key: handle.clone(),
                    })
                }
                1 => matches.remove(0),
                _ => {
                    return Err(DecisionError::Ambiguous {
                        handle: handle.clone(),
                        ids: matches.iter().map(|o| o.id().to_string()).collect(),
                    })
                }
            }
        }
    };
    reader.full(&object).await
}

/// One read of the decisions: the repository space, what "on main" is read from, and every
/// supersession, both ways.
struct Reader<'a> {
    opened: &'a Opened,
    space: SpaceId,
    main: Main,
    /// For each superseded decision, the decisions that supersede it.
    newer: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
    /// For each decision, the decisions it supersedes.
    older: BTreeMap<ObjectId, BTreeSet<ObjectId>>,
}

impl<'a> Reader<'a> {
    async fn new(opened: &'a Opened) -> Result<Reader<'a>, DecisionError> {
        let (space, _) = repository(opened)?;
        let mut newer: BTreeMap<ObjectId, BTreeSet<ObjectId>> = BTreeMap::new();
        let mut older: BTreeMap<ObjectId, BTreeSet<ObjectId>> = BTreeMap::new();
        for supersession in opened.find(&space, SUPERSESSION, "byDate", vec![]).await? {
            let (Some(decision), Some(supersedes)) = (
                supersession.get::<ObjectId>("decision")?,
                supersession.get::<ObjectId>("supersedes")?,
            ) else {
                continue;
            };
            newer.entry(supersedes).or_default().insert(decision);
            older.entry(decision).or_default().insert(supersedes);
        }
        Ok(Reader {
            opened,
            space,
            main: Main::of(opened),
            newer,
            older,
        })
    }

    /// The decisions `filter` selects, oldest first.
    async fn select(&self, filter: &DecisionFilter) -> Result<Vec<Object>, DecisionError> {
        if let Some(since) = &filter.since {
            if !is_date(since) {
                return Err(DecisionError::NotADate {
                    text: since.clone(),
                });
            }
        }
        let mut found = match (&filter.ticket, &filter.topic) {
            (Some(label), _) => self.joined(SUBJECT, "byLabel", label).await?,
            (None, Some(topic)) => self.joined(TOPIC, "byTopic", topic).await?,
            (None, None) => {
                self.opened
                    .find(&self.space, DECISION, "byDate", vec![])
                    .await?
            }
        };
        if let (Some(_), Some(topic)) = (&filter.ticket, &filter.topic) {
            let with_topic: BTreeSet<ObjectId> = self
                .joined(TOPIC, "byTopic", topic)
                .await?
                .iter()
                .map(Object::id)
                .collect();
            found.retain(|o| with_topic.contains(&o.id()));
        }
        let mut selected = Vec::new();
        for object in found {
            let date = text(&object, "date")?;
            if filter.since.as_ref().is_some_and(|since| date < *since) {
                continue;
            }
            if filter.current && self.newer.contains_key(&object.id()) {
                continue;
            }
            selected.push((date, text(&object, "handle")?, object));
        }
        selected.sort_by(|a, b| (&a.0, &a.1, a.2.id()).cmp(&(&b.0, &b.1, b.2.id())));
        Ok(selected.into_iter().map(|(_, _, object)| object).collect())
    }

    /// The decisions the join objects of `collection` that `index` finds for `value` link to,
    /// each once.
    async fn joined(
        &self,
        collection: &str,
        index: &str,
        value: &str,
    ) -> Result<Vec<Object>, DecisionError> {
        let mut seen = BTreeSet::new();
        let mut decisions = Vec::new();
        for join in self
            .opened
            .find(&self.space, collection, index, vec![Value::from(value)])
            .await?
        {
            let Some(id) = join.get::<ObjectId>("decision")? else {
                continue;
            };
            if !seen.insert(id) {
                continue;
            }
            if let Some(object) = self.opened.get(&self.space, DECISION, id).await? {
                decisions.push(object);
            }
        }
        Ok(decisions)
    }

    /// The index line of the stored decision `object`.
    async fn line(&self, object: &Object) -> Result<DecisionIndexLine, DecisionError> {
        let superseded_by = self.linked(self.newer.get(&object.id())).await?;
        Ok(DecisionIndexLine {
            id: object.id().to_string(),
            handle: text(object, "handle")?,
            date: text(object, "date")?,
            tickets: text(object, "tickets")?,
            title: text(object, "title")?,
            in_force: superseded_by.is_empty(),
            on_main: on_main(self.opened, &self.space, object, &self.main).await?,
            superseded_by,
            decided_by: text(object, "decidedBy")?,
            why: text(object, "why")?,
        })
    }

    /// The stored decision `object` in full.
    async fn full(&self, object: &Object) -> Result<Decision, DecisionError> {
        let line = self.line(object).await?;
        Ok(Decision {
            subjects: self.subjects(object, &line.tickets).await?,
            topics: self.topics(object.id()).await?,
            decided_by: line.decided_by,
            why: line.why,
            instead_of: text(object, "insteadOf")?,
            body: text(object, "body")?,
            supersedes: self.linked(self.older.get(&object.id())).await?,
            pr: object.get::<&str>("pr")?.map(str::to_owned),
            author: text(object, "author")?,
            edited: None,
            deleted: object.deleted(),
            id: line.id,
            handle: line.handle,
            date: line.date,
            tickets: line.tickets,
            title: line.title,
            superseded_by: line.superseded_by,
            in_force: line.in_force,
            on_main: line.on_main,
        })
    }

    /// The decisions `ids`, in date order, the same day by handle.
    async fn linked(&self, ids: Option<&BTreeSet<ObjectId>>) -> Result<Vec<Linked>, DecisionError> {
        let mut found = Vec::new();
        for id in ids.into_iter().flatten() {
            if let Some(object) = self.opened.get(&self.space, DECISION, *id).await? {
                let linked = Linked {
                    id: id.to_string(),
                    handle: text(&object, "handle")?,
                };
                found.push((text(&object, "date")?, linked));
            }
        }
        found.sort_by(|a, b| (&a.0, &a.1.handle).cmp(&(&b.0, &b.1.handle)));
        Ok(found.into_iter().map(|(_, linked)| linked).collect())
    }

    /// The topics of the decision `id`, in alphabetical order.
    async fn topics(&self, id: ObjectId) -> Result<Vec<String>, DecisionError> {
        let mut topics = BTreeSet::new();
        for topic in self
            .opened
            .find(&self.space, TOPIC, "byDecision", vec![Value::from(id)])
            .await?
        {
            topics.insert(text(&topic, "topic")?);
        }
        Ok(topics.into_iter().collect())
    }

    /// Every subject of the decision `object`, read through `byDecision`: first those its
    /// `tickets` names, in their order, a range expanded, then the rest by label (NXS-306). A
    /// subject that links a ticket of the space names it.
    async fn subjects(
        &self,
        object: &Object,
        tickets: &str,
    ) -> Result<Vec<Subject>, DecisionError> {
        let mut named: Vec<String> = Vec::new();
        if tickets != "no ticket" {
            for label in tickets.split(',').map(str::trim) {
                for id in expand(label).unwrap_or_else(|_| vec![label.to_owned()]) {
                    if !named.contains(&id) {
                        named.push(id);
                    }
                }
            }
        }
        let mut found: Vec<(String, Option<ObjectId>)> = Vec::new();
        for subject in self
            .opened
            .find(
                &self.space,
                SUBJECT,
                "byDecision",
                vec![Value::from(object.id())],
            )
            .await?
        {
            let label = text(&subject, "label")?;
            if found.iter().all(|(seen, _)| *seen != label) {
                found.push((label, subject.get::<ObjectId>("ticket")?));
            }
        }
        let place = |label: &str| named.iter().position(|n| n == label).unwrap_or(named.len());
        found.sort_by(|a, b| (place(&a.0), &a.0).cmp(&(place(&b.0), &b.0)));
        let mut subjects = Vec::with_capacity(found.len());
        for (label, ticket) in found {
            let status = match ticket {
                None => None,
                Some(id) => Some(match self.opened.get(&self.space, TICKET, id).await? {
                    Some(t) if !t.deleted() => "ok",
                    _ => "missing",
                }),
            };
            subjects.push(Subject {
                label,
                kind: SubjectKind::Ticket,
                space: None,
                object: ticket.map(|id| id.to_string()),
                status: status.map(str::to_owned),
            });
        }
        Ok(subjects)
    }
}

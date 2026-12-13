//! `nxs status write` (RFC 0007, "Writing a note", "Correcting a note"): checks a note, computes
//! its health again on this member's copy for the note's `since` and `until`, and writes the
//! note, its lines and one `statusGoal` per goal in focus as one change of the repository space,
//! so they arrive together on every member or not at all. Every check runs before the write, and
//! a refusal writes nothing.
//!
//! `repository`, `author`, `health_computed` and the goals are the store's: the repository's
//! short name from the git remote `origin`, the writer's member id, and what the rule saw. A
//! note of a day the local copy already holds, uncorrected, is written all the same; the writer
//! learns of it from [`WrittenNote::same_day`]. The status collections are write-once, so a note
//! is corrected by a new note that names it in `corrects`, never rewritten.

use std::collections::BTreeSet;

use nocentraldb::{MemberId, ObjectId, Reference, Value};

use super::draft::{health_of, DraftGoal, BY_DATE, NOTES};
use super::health::{Health, HealthBasis, Period, Verdict};
use super::note::{
    Elsewhere, NewStatusNote, NewTarget, NoteItem, NoteRef, NoteTarget, StatusNote, TargetState,
    WrittenNote,
};
use super::StatusError;
use super::{check, elsewhere};
use crate::decisions::{self, DecisionError, DecisionKey};
use crate::id::SpaceId;
use crate::members::record;
use crate::opened::Opened;
use crate::tickets::{self, TicketError, TicketQuery};

const ITEMS: &str = "statusItem";
const GOALS: &str = "statusGoal";

/// Checks `new` and writes it into the repository space of `opened`, as one change; returns the
/// note as stored, with the other notes of its day that no note corrects.
pub async fn write(opened: &Opened, new: NewStatusNote) -> Result<WrittenNote, StatusError> {
    let (since, until) = check::note(&new)?;
    let (space, held) = tickets::repository_space(opened)?;
    opened.check_write(&space, NOTES)?;
    let me = me(held).await?;
    let role = record::read(opened.db(), held, me)
        .await
        .map_err(|e| StatusError::Database {
            message: e.to_string(),
        })?
        .and_then(|r| r.role);
    check::writer(role.as_deref())?;
    let corrects = match &new.corrects {
        Some(id) => Some(corrected(opened, &space, id, &new.date).await?),
        None => None,
    };
    let items = targets(opened, &space, &new).await?;
    let same_day = same_day(opened, &space, &new.date, corrects.as_ref()).await?;
    let span = Period {
        since: since.clone(),
        until: until.clone(),
    };
    let query = |owner| TicketQuery {
        now: Some(until.clone()),
        owner,
        ..TicketQuery::default()
    };
    let every = tickets::list(opened, query(false)).await?.items;
    let queue = tickets::list(opened, query(true)).await?.items;
    let (computed, goals) = health_of(opened, &every, &queue, &span).await?;
    let (health, health_why) =
        check::health(new.health, new.health_why.as_deref(), computed.computed)?;
    let repository = opened
        .checkout()
        .and_then(|checkout| crate::requests::origin_name(&checkout.path));
    let author = me.to_string();
    let note = StatusNote {
        id: String::new(),
        space: space.to_string(),
        repository,
        date: new.date,
        time_zone: new.time_zone,
        since,
        until,
        health,
        health_computed: computed.computed,
        health_why,
        health_basis: computed.basis,
        goals,
        headline: new.headline,
        body: new.body,
        items,
        corrects,
        corrected_by: None,
        corrected: Vec::new(),
        author,
        deleted: false,
    };
    let refs = goal_refs(&note.goals)?;
    let mut id = None;
    opened
        .write(&space, |w| {
            let created = w.create(NOTES, note_values(&note))?;
            id = Some(created);
            let date = || Value::from(note.date.as_str());
            for item in &note.items {
                let mut values = vec![
                    ("note", Value::from(created)),
                    ("kind", Value::from(item.kind.name().unwrap_or_default())),
                    ("position", Value::from(i64::from(item.position))),
                    ("text", Value::from(item.text.as_str())),
                    ("date", date()),
                ];
                values.extend(target_values(item.target.as_ref()));
                w.create(ITEMS, values)?;
            }
            for (goal, reference) in note.goals.iter().zip(&refs) {
                let c = &goal.counts;
                let count = |n: u32| Value::from(i64::from(n));
                let values = vec![
                    ("note", Value::from(created)),
                    ("goal", Value::from(*reference)),
                    ("label", Value::from(goal.label.as_str())),
                    ("position", Value::from(i64::from(goal.position))),
                    ("verdict", Value::from(verdict(goal.verdict))),
                    ("open", count(c.open)),
                    ("inProgress", count(c.in_progress)),
                    ("ready", count(c.ready)),
                    ("blocked", count(c.blocked)),
                    ("doneInPeriod", count(c.done_in_period)),
                    ("overdue", count(c.overdue)),
                    ("flagged", count(c.flagged)),
                    ("waitingForOwner", count(c.waiting_for_owner)),
                    ("date", date()),
                ];
                w.create(GOALS, values)?;
            }
            Ok(())
        })
        .await?;
    let id = id.map(|id| id.to_string()).unwrap_or_default();
    let note = super::read::by_id(opened, &id).await?;
    Ok(WrittenNote { note, same_day })
}

/// The member the database runs as, in the repository space.
async fn me(space: &nocentraldb::Space) -> Result<MemberId, StatusError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id)
        .ok_or_else(|| StatusError::Database {
            message: "this database's member is not a member of the repository space".to_owned(),
        })
}

/// The note `id` names, which must be a note of this space of `date`.
async fn corrected(
    opened: &Opened,
    space: &SpaceId,
    id: &str,
    date: &str,
) -> Result<NoteRef, StatusError> {
    let unknown = || StatusError::UnknownNote { id: id.to_owned() };
    let object_id = id.parse::<ObjectId>().map_err(|_| unknown())?;
    let object = opened
        .get(space, NOTES, object_id)
        .await?
        .filter(|o| !o.deleted())
        .ok_or_else(unknown)?;
    let its_date = object.get::<&str>("date")?.unwrap_or_default().to_owned();
    if its_date != date {
        return Err(StatusError::CorrectsOtherDate {
            id: object_id.to_string(),
            date: its_date,
            expected: date.to_owned(),
        });
    }
    Ok(NoteRef {
        id: object_id.to_string(),
        headline: object
            .get::<&str>("headline")?
            .unwrap_or_default()
            .to_owned(),
    })
}

/// The notes of `date` in this space that no note corrects and that the new note does not
/// correct either, in id order.
async fn same_day(
    opened: &Opened,
    space: &SpaceId,
    date: &str,
    corrects: Option<&NoteRef>,
) -> Result<Vec<String>, StatusError> {
    let mut corrected: BTreeSet<String> = corrects.iter().map(|c| c.id.clone()).collect();
    let mut of_day = BTreeSet::new();
    for object in opened.find(space, NOTES, BY_DATE, Vec::new()).await? {
        if object.deleted() {
            continue;
        }
        if let Some(id) = object.get::<ObjectId>("corrects")? {
            corrected.insert(id.to_string());
        }
        if object.get::<&str>("date")? == Some(date) {
            of_day.insert(object.id().to_string());
        }
    }
    Ok(of_day.difference(&corrected).cloned().collect())
}

/// The lines of `new`, each with its place within its kind and its target resolved in the local
/// copy, a target by key in the spaces it holds other than `own`, by kind and then position.
async fn targets(
    opened: &Opened,
    own: &SpaceId,
    new: &NewStatusNote,
) -> Result<Vec<NoteItem>, StatusError> {
    let mut items = Vec::new();
    for (i, item) in new.items.iter().enumerate() {
        let unknown = |text: &str| StatusError::UnknownTarget {
            field: format!("items[{i}].target"),
            text: text.to_owned(),
        };
        let target = match &item.target {
            None => None,
            Some(NewTarget::Ticket(text)) => match tickets::show(opened, text).await {
                Ok(t) => Some(NoteTarget::Ticket {
                    id: t.id,
                    label: t.key,
                    status: t.status,
                    done: t.derived.done,
                    on_main: t.derived.on_main,
                }),
                Err(TicketError::Database { message }) => {
                    return Err(StatusError::Database { message })
                }
                Err(_) => return Err(unknown(text)),
            },
            Some(NewTarget::Decision(text)) => {
                match decisions::show(opened, &DecisionKey::from(text.as_str())).await {
                    Ok(d) => Some(NoteTarget::Decision {
                        id: d.id,
                        label: d.handle,
                        in_force: d.in_force,
                    }),
                    Err(DecisionError::Database { message }) => {
                        return Err(StatusError::Database { message })
                    }
                    Err(_) => return Err(unknown(text)),
                }
            }
            Some(NewTarget::Pr(url)) => Some(NoteTarget::Pr {
                url: url.clone(),
                label: check::pr_label(url).unwrap_or_else(|| url.clone()),
                state: None,
                on_main: None,
            }),
            Some(NewTarget::Elsewhere(e)) => Some(elsewhere_target(e.clone())),
            Some(NewTarget::ElsewhereKey { kind, key }) => {
                let field = format!("items[{i}].target");
                let found = elsewhere::resolve(opened, own, *kind, key, field).await?;
                Some(elsewhere_target(found))
            }
        };
        let position = new.items[..i]
            .iter()
            .filter(|o| o.kind == item.kind)
            .count()
            + 1;
        items.push(NoteItem {
            kind: item.kind.clone(),
            position: u32::try_from(position).unwrap_or(u32::MAX),
            text: item.text.clone(),
            target,
            open: None,
        });
    }
    items.sort_by(|a, b| (&a.kind, a.position).cmp(&(&b.kind, b.position)));
    Ok(items)
}

/// A line's target in another space, as written: its state is read again when the note is.
fn elsewhere_target(target: Elsewhere) -> NoteTarget {
    NoteTarget::Elsewhere {
        kind: Some(target.kind),
        space: target.space,
        id: target.id,
        label: target.label,
        state: TargetState::Ok,
        status: None,
        done: None,
    }
}

/// The reference to each goal in the coordination space.
fn goal_refs(goals: &[DraftGoal]) -> Result<Vec<Reference>, StatusError> {
    goals
        .iter()
        .map(|g| {
            let space = g.space.parse::<SpaceId>();
            let id = g.id.parse::<ObjectId>();
            match (space, id) {
                (Ok(space), Ok(id)) => Ok(Reference::new(space.0, id)),
                _ => Err(StatusError::Database {
                    message: format!("the goal {}/{} is no reference", g.space, g.id),
                }),
            }
        })
        .collect()
}

fn note_values(note: &StatusNote) -> Vec<(&'static str, Value)> {
    let mut values = vec![
        ("date", Value::from(note.date.as_str())),
        ("timeZone", Value::from(note.time_zone.as_str())),
        ("since", Value::from(note.since.as_str())),
        ("until", Value::from(note.until.as_str())),
        ("headline", Value::from(note.headline.as_str())),
        ("body", Value::from(note.body.as_str())),
        ("author", Value::from(note.author.as_str())),
    ];
    if let Some(repository) = &note.repository {
        values.push(("repository", Value::from(repository.as_str())));
    }
    if let Some(health) = note.health {
        values.push(("health", Value::from(stored(health))));
    }
    if let Some(health) = note.health_computed {
        values.push(("healthComputed", Value::from(stored(health))));
    }
    if let Some(why) = &note.health_why {
        values.push(("healthWhy", Value::from(why.as_str())));
    }
    if let Some(basis) = note.health_basis {
        values.push(("healthBasis", Value::from(basis_stored(basis))));
    }
    if let Some(corrects) = &note.corrects {
        if let Ok(id) = corrects.id.parse::<ObjectId>() {
            values.push(("corrects", Value::from(id)));
        }
    }
    values
}

fn target_values(target: Option<&NoteTarget>) -> Vec<(&'static str, Value)> {
    let link = |id: &str| id.parse::<ObjectId>().ok().map(Value::from);
    match target {
        None => Vec::new(),
        Some(NoteTarget::Ticket { id, label, .. }) => link(id)
            .map(|v| vec![("ticket", v), ("label", Value::from(label.as_str()))])
            .unwrap_or_default(),
        Some(NoteTarget::Decision { id, label, .. }) => link(id)
            .map(|v| vec![("decision", v), ("label", Value::from(label.as_str()))])
            .unwrap_or_default(),
        Some(NoteTarget::Pr { url, label, .. }) => vec![
            ("pr", Value::from(url.as_str())),
            ("label", Value::from(label.as_str())),
        ],
        Some(NoteTarget::Missing { .. }) => Vec::new(),
        Some(NoteTarget::Elsewhere {
            space, id, label, ..
        }) => {
            let space = space.parse::<SpaceId>();
            let id = id.parse::<ObjectId>();
            match (space, id) {
                (Ok(space), Ok(id)) => vec![
                    ("elsewhere", Value::from(Reference::new(space.0, id))),
                    ("label", Value::from(label.as_str())),
                ],
                _ => Vec::new(),
            }
        }
    }
}

/// A health as the model stores it.
fn stored(health: Health) -> &'static str {
    match health {
        Health::OnTrack => "onTrack",
        Health::AtRisk => "atRisk",
        Health::OffTrack => "offTrack",
    }
}

fn basis_stored(basis: HealthBasis) -> &'static str {
    match basis {
        HealthBasis::NoCoordinationSpace => "noCoordinationSpace",
        HealthBasis::NoGoalInFocus => "noGoalInFocus",
        HealthBasis::NoWorkForGoals => "noWorkForGoals",
    }
}

fn verdict(verdict: Verdict) -> &'static str {
    match verdict {
        Verdict::OnTrack => "onTrack",
        Verdict::AtRisk => "atRisk",
        Verdict::OffTrack => "offTrack",
        Verdict::NoWork => "noWork",
    }
}

//! One stored note, read back (RFC 0007, "Reading notes", "Derived state"): the `statusNote`
//! object with its lines through `statusItem.byNote` and what the health rule saw through
//! `statusGoal.byNote`, each line with its target now ([`super::now`]), and the note that
//! corrects it through `statusNote.byCorrects`. A line of a kind this version does not know reads
//! as [`ItemKind::Unknown`], with its position, text and target as stored. Its name reads as
//! `None`: NoCentralDB reads an option the lock does not declare as unset.

use nocentraldb::{Object, ObjectId, Reference, Value};

use super::draft::{DraftGoal, NOTES};
use super::health::{Counts, Health, HealthBasis, Verdict};
use super::lines::ItemKind;
use super::note::{NoteItem, NoteRef, StatusNote};
use super::now::{self, Home};
use super::StatusError;
use crate::opened::Opened;

const ITEMS: &str = "statusItem";
const GOALS: &str = "statusGoal";
const BY_NOTE: &str = "byNote";
const BY_CORRECTS: &str = "byCorrects";

/// The note `object` of `home`, with its lines, its goals and the note that corrects it;
/// `corrected` is left empty.
pub(super) async fn read(
    opened: &Opened,
    home: &Home<'_>,
    object: &Object,
) -> Result<StatusNote, StatusError> {
    let id = object.id();
    let text = |field| -> Result<String, StatusError> {
        Ok(object.get::<&str>(field)?.unwrap_or_default().to_owned())
    };
    let optional = |field| -> Result<Option<String>, StatusError> {
        Ok(object.get::<&str>(field)?.map(str::to_owned))
    };
    let corrects = match object.get::<ObjectId>("corrects")? {
        Some(older) => Some(reference(home, older).await?),
        None => None,
    };
    Ok(StatusNote {
        id: id.to_string(),
        space: home.space.to_string(),
        repository: optional("repository")?,
        date: text("date")?,
        time_zone: text("timeZone")?,
        since: text("since")?,
        until: text("until")?,
        health: optional("health")?.as_deref().and_then(health),
        health_computed: optional("healthComputed")?.as_deref().and_then(health),
        health_why: optional("healthWhy")?,
        health_basis: optional("healthBasis")?.as_deref().and_then(basis),
        goals: goals(opened, home, id).await?,
        headline: text("headline")?,
        body: text("body")?,
        items: items(opened, home, id).await?,
        corrects,
        corrected_by: corrected_by(opened, home, id).await?,
        corrected: Vec::new(),
        author: text("author")?,
        deleted: object.deleted(),
    })
}

/// The note `id` of `home` as another note names it: its id and headline, the headline empty
/// when the copy does not hold it.
pub(super) async fn reference(home: &Home<'_>, id: ObjectId) -> Result<NoteRef, StatusError> {
    let headline = match home.held.get(NOTES, id).await? {
        Some(note) => note.get::<&str>("headline")?.unwrap_or_default().to_owned(),
        None => String::new(),
    };
    Ok(NoteRef {
        id: id.to_string(),
        headline,
    })
}

/// The note that corrects the note `id`: of several, the newest by `until`, then by id.
async fn corrected_by(
    opened: &Opened,
    home: &Home<'_>,
    id: ObjectId,
) -> Result<Option<NoteRef>, StatusError> {
    let found = opened
        .find_in(home.held, NOTES, BY_CORRECTS, vec![Value::from(id)])
        .await?;
    let mut newest: Option<(String, String, String)> = None;
    for note in found.iter().filter(|n| !n.deleted()) {
        let until = note.get::<&str>("until")?.unwrap_or_default().to_owned();
        let candidate = (until, note.id().to_string(), {
            note.get::<&str>("headline")?.unwrap_or_default().to_owned()
        });
        if newest
            .as_ref()
            .is_none_or(|n| (&candidate.0, &candidate.1) > (&n.0, &n.1))
        {
            newest = Some(candidate);
        }
    }
    Ok(newest.map(|(_, id, headline)| NoteRef { id, headline }))
}

/// The lines of the note `id`, by kind in the order `changed`, `works`, `waits`, `decided`,
/// `blocked`, then by position.
async fn items(
    opened: &Opened,
    home: &Home<'_>,
    id: ObjectId,
) -> Result<Vec<NoteItem>, StatusError> {
    let mut items = Vec::new();
    for line in opened
        .find_in(home.held, ITEMS, BY_NOTE, vec![Value::from(id)])
        .await?
    {
        if line.deleted() {
            continue;
        }
        let kind = kind(line.get::<&str>("kind")?);
        let target = now::target(opened, home, &line).await?;
        items.push(NoteItem {
            open: now::open(&kind, target.as_ref()),
            kind,
            position: count(line.get::<i64>("position")?),
            text: line.get::<&str>("text")?.unwrap_or_default().to_owned(),
            target,
        });
    }
    items.sort_by(|a, b| (&a.kind, a.position).cmp(&(&b.kind, b.position)));
    Ok(items)
}

/// What the health rule saw for each goal in focus, in the goals' order.
async fn goals(
    opened: &Opened,
    home: &Home<'_>,
    id: ObjectId,
) -> Result<Vec<DraftGoal>, StatusError> {
    let mut goals = Vec::new();
    for goal in opened
        .find_in(home.held, GOALS, BY_NOTE, vec![Value::from(id)])
        .await?
    {
        if goal.deleted() {
            continue;
        }
        let Some(target) = goal.get::<Reference>("goal")? else {
            continue;
        };
        let n = |field| -> Result<u32, StatusError> { Ok(count(goal.get::<i64>(field)?)) };
        goals.push(DraftGoal {
            id: target.id.to_string(),
            space: crate::id::SpaceId(target.space).to_string(),
            label: goal.get::<&str>("label")?.unwrap_or_default().to_owned(),
            position: n("position")?,
            verdict: goal
                .get::<&str>("verdict")?
                .and_then(verdict)
                .unwrap_or(Verdict::NoWork),
            counts: Counts {
                open: n("open")?,
                in_progress: n("inProgress")?,
                ready: n("ready")?,
                blocked: n("blocked")?,
                done_in_period: n("doneInPeriod")?,
                overdue: n("overdue")?,
                flagged: n("flagged")?,
                waiting_for_owner: n("waitingForOwner")?,
            },
            state: now::goal_state(opened, target).await?,
        });
    }
    goals.sort_by_key(|g| g.position);
    Ok(goals)
}

fn count(n: Option<i64>) -> u32 {
    n.and_then(|n| u32::try_from(n).ok()).unwrap_or_default()
}

/// A line's kind as stored; unset when a later version wrote a kind this version's lock does not
/// declare, since NoCentralDB reads an option its lock does not declare as unset until NOC-940
/// keeps it; the name of such a kind is then `None`.
fn kind(stored: Option<&str>) -> ItemKind {
    match stored {
        Some("changed") => ItemKind::Changed,
        Some("works") => ItemKind::Works,
        Some("waits") => ItemKind::Waits,
        Some("decided") => ItemKind::Decided,
        Some("blocked") => ItemKind::Blocked,
        other => ItemKind::Unknown(other.map(str::to_owned)),
    }
}

/// A health as the model stores it, read.
fn health(stored: &str) -> Option<Health> {
    Some(match stored {
        "onTrack" => Health::OnTrack,
        "atRisk" => Health::AtRisk,
        "offTrack" => Health::OffTrack,
        _ => return None,
    })
}

fn basis(stored: &str) -> Option<HealthBasis> {
    Some(match stored {
        "noCoordinationSpace" => HealthBasis::NoCoordinationSpace,
        "noGoalInFocus" => HealthBasis::NoGoalInFocus,
        "noWorkForGoals" => HealthBasis::NoWorkForGoals,
        _ => return None,
    })
}

fn verdict(stored: &str) -> Option<Verdict> {
    Some(match stored {
        "onTrack" => Verdict::OnTrack,
        "atRisk" => Verdict::AtRisk,
        "offTrack" => Verdict::OffTrack,
        "noWork" => Verdict::NoWork,
        _ => return None,
    })
}

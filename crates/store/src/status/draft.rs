//! `nxs status draft` (RFC 0007, "Writing a note"): the facts a note is written from, read from
//! the local copy only. The period and the day ([`super::period`]), the lines that can be
//! gathered without judgement ([`super::lines`]), the health the rule computes with what it
//! computed it from ([`super::health`]), and where the team's template is.
//!
//! A draft is deterministic: the same copy, period and options give the same draft. `works` stays
//! empty, and no pull request is gathered, since `nxs` reads no network.

use std::collections::{BTreeMap, BTreeSet};

use super::health::{self, Counts, Health, HealthBasis, HealthTicket, Period, Verdict};
use super::lines::{self, StatusItem};
use super::note::TargetState;
use super::period::{self, NoteUntil};
use super::StatusError;
use crate::decisions::{self, DecisionFilter};
use crate::goals::refs;
use crate::opened::Opened;
use crate::tickets::{self, Focus, Ticket, TicketQuery};

/// The template's path, relative to the repository's root (RFC 0007, "The template").
pub const TEMPLATE: &str = "factory/status-note.md";

pub(super) const NOTES: &str = "statusNote";
pub(super) const BY_DATE: &str = "byDate";

/// What `nxs status draft` takes; every option has a default.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct DraftOptions {
    /// The start of the period, RFC 3339; by default the `until` of the newest note no note
    /// corrects, else 24 hours before `until`.
    pub since: Option<String>,
    /// The day the note reports on, `YYYY-MM-DD`; by default the day `until` falls on.
    pub date: Option<String>,
    /// The IANA zone the day is counted in; by default the machine's local zone.
    pub time_zone: Option<String>,
    /// The time the draft is gathered at, `until`, RFC 3339; now by default.
    pub now: Option<String>,
}

/// The draft of a note: the note's fields without its ids, `headline` and `body` empty.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusDraft {
    /// The repository space's id.
    pub space: String,
    /// The repository's short name, from the git remote `origin`; `None` without one.
    pub repository: Option<String>,
    pub date: String,
    pub time_zone: String,
    /// RFC 3339 in UTC.
    pub since: String,
    /// RFC 3339 in UTC.
    pub until: String,
    /// The health the rule computes; the writer may override it.
    pub health: Option<Health>,
    pub health_computed: Option<Health>,
    pub health_basis: Option<HealthBasis>,
    /// Every goal in focus, in its order, as the rule saw it.
    pub goals: Vec<DraftGoal>,
    /// The lines, by kind in the order `changed`, `works`, `waits`, `decided`, `blocked`, then by
    /// position.
    pub items: Vec<StatusItem>,
    pub template: Template,
}

/// One goal in focus as the health rule saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DraftGoal {
    /// The goal's object id.
    pub id: String,
    /// The coordination space's id.
    pub space: String,
    /// The goal's key and title, such as `cb.1 Win 20 paying customers`.
    pub label: String,
    pub position: u32,
    pub verdict: Verdict,
    pub counts: Counts,
    /// How the reader resolves the goal now: `ok` in a draft, which read it.
    pub state: TargetState,
}

/// Where the team's template is, and whether it exists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Template {
    /// Relative to the repository's root.
    pub path: String,
    pub exists: bool,
}

/// Gathers the draft of a note from the local copy of `opened`, as `options` asks.
pub async fn draft(opened: &Opened, options: &DraftOptions) -> Result<StatusDraft, StatusError> {
    let now = match &options.now {
        Some(now) => now.clone(),
        None => tickets::time::now(),
    };
    let (space, _) = tickets::repository_space(opened)?;
    let notes = notes(opened, &space).await?;
    let newest = period::newest_until(&notes);
    let (since, until) = period::period(options.since.as_deref(), newest.as_deref(), &now)?;
    let time_zone = match &options.time_zone {
        Some(zone) => zone.clone(),
        None => period::local_zone(),
    };
    let date = match &options.date {
        Some(date) if decisions::date::is_date(date) => date.clone(),
        Some(date) => return Err(StatusError::NotADate { text: date.clone() }),
        None => period::day_in(&until, &time_zone)?,
    };
    let every = tickets::list(
        opened,
        TicketQuery {
            now: Some(until.clone()),
            ..TicketQuery::default()
        },
    )
    .await?
    .items;
    let queue = tickets::list(
        opened,
        TicketQuery {
            now: Some(until.clone()),
            owner: true,
            ..TicketQuery::default()
        },
    )
    .await?
    .items;
    let first_day = period::day_in(&since, &time_zone)?;
    let last_day = period::day_in(&until, &time_zone)?;
    let decided = decisions::list_full(
        opened,
        &DecisionFilter {
            since: Some(first_day),
            ..DecisionFilter::default()
        },
    )
    .await?
    .into_iter()
    .filter(|d| d.date <= last_day && !d.deleted)
    .collect::<Vec<_>>();
    let span = Period {
        since: since.clone(),
        until: until.clone(),
    };
    let items = lines::gather(&every, &decided, &queue, &span);
    let (health, goals) = health_of(opened, &every, &queue, &span).await?;
    let template = match opened.checkout() {
        Some(checkout) => Template {
            path: TEMPLATE.to_owned(),
            exists: checkout.path.join(TEMPLATE).is_file(),
        },
        None => Template {
            path: TEMPLATE.to_owned(),
            exists: false,
        },
    };
    let repository = opened
        .checkout()
        .and_then(|checkout| crate::requests::origin_name(&checkout.path));
    Ok(StatusDraft {
        space: space.to_string(),
        repository,
        date,
        time_zone,
        since,
        until,
        health: health.computed,
        health_computed: health.computed,
        health_basis: health.basis,
        goals,
        items,
        template,
    })
}

/// Every note of the repository space `space`, as the period reads it.
async fn notes(opened: &Opened, space: &crate::id::SpaceId) -> Result<Vec<NoteUntil>, StatusError> {
    let mut notes = Vec::new();
    for object in opened.find(space, NOTES, BY_DATE, Vec::new()).await? {
        if object.deleted() {
            continue;
        }
        let Some(until) = object.get::<&str>("until")? else {
            continue;
        };
        notes.push(NoteUntil {
            id: object.id().to_string(),
            until: until.to_owned(),
            corrects: object
                .get::<nocentraldb::ObjectId>("corrects")?
                .map(|id| id.to_string()),
        });
    }
    Ok(notes)
}

/// The health the rule computes over `every` ticket in `span`, and the goals in focus it went by.
pub(super) async fn health_of(
    opened: &Opened,
    every: &[Ticket],
    queue: &[Ticket],
    span: &Period,
) -> Result<(health::NoteHealth, Vec<DraftGoal>), StatusError> {
    let focused = refs::in_focus(opened).await?;
    let queued: BTreeSet<&str> = queue.iter().map(|t| t.key.as_str()).collect();
    let mut input = Vec::new();
    for ticket in every {
        let goal = match (ticket.derived.focus, &ticket.derived.focus_goal) {
            (Some(Focus::Direct | Focus::Inherited), Some(goal)) => Some(goal.id.clone()),
            _ => None,
        };
        let live = ticket.status == "open" || ticket.status == "in_progress";
        let waits = queued.contains(ticket.key.as_str())
            || (live && goal.is_some() && waits_through_deps(opened, ticket, &queued).await?);
        input.push(HealthTicket {
            status: ticket.status.clone(),
            resolution: ticket.resolution.clone(),
            ready: ticket.derived.ready == Some(true),
            blocked: ticket.derived.blocked == Some(true),
            flags: ticket.derived.flags.clone(),
            due: ticket.due.clone(),
            closed_at: ticket.closed_at.clone(),
            archived: ticket.archived_at.is_some(),
            waits_for_owner: waits,
            focus_goal: goal,
        });
    }
    let ids: Option<Vec<String>> = focused
        .as_ref()
        .map(|goals| goals.iter().map(|g| g.target.id.to_string()).collect());
    let computed = health::health(ids.as_deref(), &input, span);
    let labels: BTreeMap<String, (String, String)> = focused
        .unwrap_or_default()
        .into_iter()
        .map(|g| {
            (
                g.target.id.to_string(),
                (g.target.space.to_string(), format!("{} {}", g.key, g.title)),
            )
        })
        .collect();
    let goals = computed
        .goals
        .iter()
        .map(|g| {
            let (space, label) = labels.get(&g.goal).cloned().unwrap_or_default();
            DraftGoal {
                id: g.goal.clone(),
                space,
                label,
                position: g.position,
                verdict: g.verdict,
                counts: g.counts,
                state: TargetState::Ok,
            }
        })
        .collect();
    Ok((computed, goals))
}

/// Whether one of `ticket`'s dependencies is in the owner's queue, `queued` by key.
async fn waits_through_deps(
    opened: &Opened,
    ticket: &Ticket,
    queued: &BTreeSet<&str>,
) -> Result<bool, StatusError> {
    if queued.is_empty() {
        return Ok(false);
    }
    let shown = tickets::show(opened, &ticket.id).await?;
    Ok(shown
        .deps
        .iter()
        .any(|dep| dep.status != "closed" && queued.contains(dep.key.as_str())))
}

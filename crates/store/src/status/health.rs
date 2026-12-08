//! A note's computed health (RFC 0007, "Health"): the counts per goal in focus over this
//! repository's tickets that rank by it, each goal's verdict, and the note's health, the worst
//! verdict among the goals that count, or why there is none.
//!
//! The rule is pure: the caller reads the goals in focus in their order and the tickets with
//! their derived state, and this module only counts and judges. Every goal in focus weighs the
//! same; its place in the order is kept, not weighed.
//!
//! Times are compared as RFC 3339 strings in UTC, as `nxs` writes them, so their byte order is
//! their order in time.

/// A ticket as the rule sees it: its status and resolution, its derived state (RFC 0002), whether
/// it waits for the owner, and the goal in focus it ranks by.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HealthTicket {
    /// `open`, `in_progress` or `closed`.
    pub status: String,
    /// Why a closed ticket is closed: `done`, `canceled` or `replaced`.
    pub resolution: Option<String>,
    pub ready: bool,
    pub blocked: bool,
    pub flags: Vec<String>,
    /// RFC 3339 in UTC.
    pub due: Option<String>,
    /// RFC 3339 in UTC.
    pub closed_at: Option<String>,
    pub archived: bool,
    /// It is in the owner's queue, or one of its unresolved dependencies is.
    pub waits_for_owner: bool,
    /// The object id of the goal in focus it ranks by, when its focus is `direct` or
    /// `inherited`; `None` otherwise.
    pub focus_goal: Option<String>,
}

/// The period a note covers, RFC 3339 in UTC.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Period {
    pub since: String,
    pub until: String,
}

/// The flags that count a ticket as `flagged`.
const FLAGS: [&str; 3] = ["cycle", "holder_gone", "pr_closed_unmerged"];

/// The counts of one goal, each over its tickets here.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Counts {
    pub open: u32,
    pub in_progress: u32,
    pub ready: u32,
    pub blocked: u32,
    pub done_in_period: u32,
    pub overdue: u32,
    pub flagged: u32,
    pub waiting_for_owner: u32,
}

impl Counts {
    /// The counts over `tickets`, all of which rank by the one goal, within `period`.
    fn of<'a>(tickets: impl Iterator<Item = &'a HealthTicket>, period: &Period) -> Counts {
        let mut counts = Counts::default();
        for ticket in tickets {
            let unclosed = matches!(ticket.status.as_str(), "open" | "in_progress");
            let add = |count: &mut u32, yes: bool| *count += u32::from(yes);
            add(&mut counts.open, unclosed);
            add(&mut counts.in_progress, ticket.status == "in_progress");
            add(&mut counts.ready, ticket.ready);
            add(&mut counts.blocked, ticket.blocked);
            add(&mut counts.done_in_period, done_in(ticket, period));
            add(
                &mut counts.overdue,
                unclosed
                    && ticket
                        .due
                        .as_deref()
                        .is_some_and(|due| due < period.until.as_str()),
            );
            add(
                &mut counts.flagged,
                unclosed
                    && ticket
                        .flags
                        .iter()
                        .any(|flag| FLAGS.contains(&flag.as_str())),
            );
            add(
                &mut counts.waiting_for_owner,
                unclosed && ticket.waits_for_owner,
            );
        }
        counts
    }

    /// The goal's verdict, by the first of the four steps that holds.
    pub fn verdict(&self) -> Verdict {
        let moved = self.in_progress > 0 || self.done_in_period > 0;
        if self.open == 0 && self.done_in_period == 0 {
            Verdict::NoWork
        } else if self.open > 0 && !moved && self.ready == 0 {
            Verdict::OffTrack
        } else if self.overdue > 0
            || self.flagged > 0
            || self.waiting_for_owner > 0
            || (self.ready > 0 && !moved)
        {
            Verdict::AtRisk
        } else {
            Verdict::OnTrack
        }
    }
}

/// Whether `ticket` was closed as `done` after `period.since` and up to `period.until`: a close at
/// `since` belongs to the note before, whose `until` it is.
fn done_in(ticket: &HealthTicket, period: &Period) -> bool {
    ticket.status == "closed"
        && ticket.resolution.as_deref() == Some("done")
        && ticket
            .closed_at
            .as_deref()
            .is_some_and(|at| period.since.as_str() < at && at <= period.until.as_str())
}

/// A goal's verdict.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    OnTrack,
    AtRisk,
    OffTrack,
    /// The goal has no work in this repository, and does not count.
    NoWork,
}

impl Verdict {
    pub fn as_str(self) -> &'static str {
        match self {
            Verdict::OnTrack => "on_track",
            Verdict::AtRisk => "at_risk",
            Verdict::OffTrack => "off_track",
            Verdict::NoWork => "no_work",
        }
    }

    /// The health it gives the note; `None` for a goal that does not count.
    pub fn health(self) -> Option<Health> {
        match self {
            Verdict::OnTrack => Some(Health::OnTrack),
            Verdict::AtRisk => Some(Health::AtRisk),
            Verdict::OffTrack => Some(Health::OffTrack),
            Verdict::NoWork => None,
        }
    }
}

/// A note's health, ordered from best to worst.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Health {
    OnTrack,
    AtRisk,
    OffTrack,
}

impl Health {
    pub fn as_str(self) -> &'static str {
        match self {
            Health::OnTrack => "on_track",
            Health::AtRisk => "at_risk",
            Health::OffTrack => "off_track",
        }
    }
}

/// Why the rule computed no health.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HealthBasis {
    /// The member holds no copy of the coordination space.
    NoCoordinationSpace,
    /// No goal is in focus.
    NoGoalInFocus,
    /// Every goal in focus has no work here.
    NoWorkForGoals,
}

impl HealthBasis {
    pub fn as_str(self) -> &'static str {
        match self {
            HealthBasis::NoCoordinationSpace => "no_coordination_space",
            HealthBasis::NoGoalInFocus => "no_goal_in_focus",
            HealthBasis::NoWorkForGoals => "no_work_for_goals",
        }
    }
}

/// One goal in focus as the rule saw it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GoalHealth {
    /// The goal's object id.
    pub goal: String,
    /// Its place in the order, `1` for the first.
    pub position: u32,
    pub counts: Counts,
    pub verdict: Verdict,
}

/// A note's computed health and what the rule saw.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NoteHealth {
    /// The worst verdict among the goals that count; `None` when there is none.
    pub computed: Option<Health>,
    /// Why `computed` is `None`; `None` when it is set.
    pub basis: Option<HealthBasis>,
    /// Every goal in focus, in its order.
    pub goals: Vec<GoalHealth>,
}

/// The health of a note over `tickets` within `period`, by `goals`, the object ids of the goals
/// in focus in their order, or `None` when the member holds no copy of the coordination space.
/// Archived tickets are left out, and a ticket counts only for the goal it ranks by.
pub fn health(goals: Option<&[String]>, tickets: &[HealthTicket], period: &Period) -> NoteHealth {
    let Some(goals) = goals else {
        return none(HealthBasis::NoCoordinationSpace, Vec::new());
    };
    if goals.is_empty() {
        return none(HealthBasis::NoGoalInFocus, Vec::new());
    }
    let goals: Vec<GoalHealth> = goals
        .iter()
        .zip(1..)
        .map(|(goal, position)| {
            let mine = tickets
                .iter()
                .filter(|t| !t.archived && t.focus_goal.as_ref() == Some(goal));
            let counts = Counts::of(mine, period);
            GoalHealth {
                goal: goal.clone(),
                position,
                counts,
                verdict: counts.verdict(),
            }
        })
        .collect();
    match goals.iter().filter_map(|g| g.verdict.health()).max() {
        Some(worst) => NoteHealth {
            computed: Some(worst),
            basis: None,
            goals,
        },
        None => none(HealthBasis::NoWorkForGoals, goals),
    }
}

fn none(basis: HealthBasis, goals: Vec<GoalHealth>) -> NoteHealth {
    NoteHealth {
        computed: None,
        basis: Some(basis),
        goals,
    }
}

//! `nxs status draft [--since <time>] [--date <YYYY-MM-DD>] [--time-zone <zone>] [--now <time>]`
//! (RFC 0007, "Writing a note"), through `Engine::status_draft`: the note's JSON without its ids,
//! `headline` and `body` empty, the health the rule computes, the lines gathered without
//! judgement, and the template's path and whether it exists. Keys are snake_case, and unset
//! values print as `null`. The same copy, period and options print the same bytes.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, DraftGoal, DraftOptions, Health, ItemTarget, Options, StatusDraft, StatusItem,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::Render;

/// The arguments of `nxs status draft`.
#[derive(Debug, Args)]
pub struct DraftArgs {
    /// The start of the period, RFC 3339; by default the end of the newest note no note corrects,
    /// else 24 hours before now.
    #[arg(long, value_name = "time")]
    since: Option<String>,
    /// The day the note reports on; by default the day now falls on in the time zone.
    #[arg(long, value_name = "YYYY-MM-DD")]
    date: Option<String>,
    /// The IANA zone the day is counted in; by default the machine's local zone.
    #[arg(long, value_name = "zone")]
    time_zone: Option<String>,
    /// The time the draft is gathered at, the end of the period, RFC 3339; now by default.
    #[arg(long, value_name = "time")]
    now: Option<String>,
}

/// Gathers the draft `args` asks for.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: DraftArgs,
) -> Result<Draft, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let draft = block_on(engine.status_draft(&DraftOptions {
        since: args.since,
        date: args.date,
        time_zone: args.time_zone,
        now: args.now,
    }))?;
    Ok(Draft::from(draft))
}

/// A draft as `nxs status draft` prints it.
#[derive(Debug, Serialize)]
pub struct Draft {
    space: String,
    repository: Option<String>,
    date: String,
    time_zone: String,
    since: String,
    until: String,
    health: Option<&'static str>,
    health_computed: Option<&'static str>,
    health_why: Option<String>,
    health_basis: Option<&'static str>,
    goals: Vec<Goal>,
    headline: String,
    body: String,
    items: Vec<Item>,
    corrects: Option<String>,
    template: Template,
}

/// A goal in focus as the rule saw it, as a draft and a note print it.
#[derive(Debug, Serialize)]
pub(super) struct Goal {
    pub(super) goal: GoalRef,
    pub(super) position: u32,
    pub(super) verdict: &'static str,
    counts: Counts,
}

#[derive(Debug, Serialize)]
pub(super) struct GoalRef {
    id: String,
    space: String,
    pub(super) label: String,
    state: &'static str,
}

#[derive(Debug, Serialize)]
struct Counts {
    open: u32,
    in_progress: u32,
    ready: u32,
    blocked: u32,
    done_in_period: u32,
    overdue: u32,
    flagged: u32,
    waiting_for_owner: u32,
}

#[derive(Debug, Serialize)]
struct Item {
    kind: String,
    position: u32,
    text: String,
    target: Option<Target>,
    open: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Target {
    Ticket {
        id: String,
        label: String,
        space: Option<String>,
        status: String,
        done: Option<bool>,
        on_main: Option<bool>,
        state: &'static str,
    },
    Decision {
        id: String,
        label: String,
        space: Option<String>,
        handle: String,
        in_force: bool,
        state: &'static str,
    },
}

#[derive(Debug, Serialize)]
struct Template {
    path: String,
    exists: bool,
}

pub(super) fn health(health: Option<Health>) -> Option<&'static str> {
    health.map(Health::as_str)
}

impl From<StatusItem> for Item {
    fn from(item: StatusItem) -> Self {
        let target = item.target.map(|target| match target {
            ItemTarget::Ticket(t) => Target::Ticket {
                id: t.id,
                label: t.label,
                space: None,
                status: t.status,
                done: t.done,
                on_main: t.on_main,
                state: "ok",
            },
            ItemTarget::Decision(d) => Target::Decision {
                id: d.id,
                handle: d.label.clone(),
                label: d.label,
                space: None,
                in_force: d.in_force,
                state: "ok",
            },
        });
        Item {
            kind: item.kind.name().unwrap_or_default().to_owned(),
            position: item.position,
            text: item.text,
            target,
            open: item.open,
        }
    }
}

impl From<StatusDraft> for Draft {
    fn from(d: StatusDraft) -> Self {
        Draft {
            space: d.space,
            repository: d.repository,
            date: d.date,
            time_zone: d.time_zone,
            since: d.since,
            until: d.until,
            health: health(d.health),
            health_computed: health(d.health_computed),
            health_why: None,
            health_basis: d.health_basis.map(|b| b.as_str()),
            goals: d.goals.into_iter().map(Goal::from).collect(),
            headline: String::new(),
            body: String::new(),
            items: d.items.into_iter().map(Item::from).collect(),
            corrects: None,
            template: Template {
                path: d.template.path,
                exists: d.template.exists,
            },
        }
    }
}

impl From<DraftGoal> for Goal {
    fn from(g: DraftGoal) -> Self {
        Goal {
            goal: GoalRef {
                id: g.id,
                space: g.space,
                label: g.label,
                state: g.state.as_str(),
            },
            position: g.position,
            verdict: g.verdict.as_str(),
            counts: Counts {
                open: g.counts.open,
                in_progress: g.counts.in_progress,
                ready: g.counts.ready,
                blocked: g.counts.blocked,
                done_in_period: g.counts.done_in_period,
                overdue: g.counts.overdue,
                flagged: g.counts.flagged,
                waiting_for_owner: g.counts.waiting_for_owner,
            },
        }
    }
}

/// The headings of the kinds, in their order (RFC 0007, "Reading notes").
pub(super) const HEADINGS: [(&str, &str); 5] = [
    ("changed", "What changed"),
    ("works", "What works now"),
    ("waits", "What waits for the owner"),
    ("decided", "What was decided"),
    ("blocked", "What broke or is blocked"),
];

impl Render for Draft {
    /// The draft as Markdown: the repository and day, the period, the computed health, one line
    /// per goal in focus, one heading per kind that has lines with a bullet per line, and the
    /// template.
    fn markdown(&self) -> String {
        let mut out = format!(
            "# {} · {} (draft)\n\n{} to {} ({})\n\nHealth: {}\n",
            self.repository.as_deref().unwrap_or("-"),
            self.date,
            self.since,
            self.until,
            self.time_zone,
            self.health_computed.or(self.health_basis).unwrap_or("none"),
        );
        for goal in &self.goals {
            out.push_str(&format!(
                "{}. {} · {}\n",
                goal.position, goal.goal.label, goal.verdict
            ));
        }
        for (kind, heading) in HEADINGS {
            let lines: Vec<&Item> = self.items.iter().filter(|i| i.kind == kind).collect();
            if lines.is_empty() {
                continue;
            }
            out.push_str(&format!("\n## {heading}\n\n"));
            for line in lines {
                let label = match &line.target {
                    Some(Target::Ticket { label, .. } | Target::Decision { label, .. }) => {
                        format!(" ({label})")
                    }
                    None => String::new(),
                };
                out.push_str(&format!("- {}{label}\n", line.text));
            }
        }
        out.push_str(&format!(
            "\nTemplate: {} ({})\n",
            self.template.path,
            if self.template.exists {
                "exists"
            } else {
                "missing"
            }
        ));
        out
    }
}

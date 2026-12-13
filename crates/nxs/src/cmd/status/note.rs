//! A note as `nxs status show`, `list` and `write` print it (RFC 0007, "Reading notes"): the
//! note's fields, its lines with their targets read now and `open`, the notes it corrects and the
//! one that corrects it. A line of a kind this version does not know prints `"kind": null` while
//! NoCentralDB reads its name as unset. `edited` is `null`, since NoCentralDB 0.1 cannot inspect a space for an
//! edit (NEX-209). Keys are snake_case, and unset values print as `null`.

use nexus_flow_facade::{ItemKind, NoteItem, NoteRef as StoreRef, NoteTarget, StatusNote};
use serde::Serialize;

use super::draft::{health, Goal, HEADINGS};
use crate::output::Render;

/// The heading of the lines of a kind this version does not know, after the five it knows.
const UNKNOWN_HEADING: &str = "Of a kind this version does not know";

/// A note as `nxs status show` prints it.
#[derive(Debug, Serialize)]
pub struct Note {
    id: String,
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
    corrects: Option<NoteRef>,
    corrected_by: Option<NoteRef>,
    corrected: Vec<NoteRef>,
    author: String,
    edited: Option<bool>,
    deleted: bool,
}

#[derive(Debug, Serialize)]
pub(super) struct NoteRef {
    id: String,
    headline: String,
}

impl From<StoreRef> for NoteRef {
    fn from(r: StoreRef) -> Self {
        NoteRef {
            id: r.id,
            headline: r.headline,
        }
    }
}

/// A line as a note prints it.
#[derive(Debug, Serialize)]
pub(super) struct Item {
    /// The kind as written; `null` for a kind this version cannot read the name of.
    pub(super) kind: Option<String>,
    position: u32,
    pub(super) text: String,
    pub(super) target: Option<Target>,
    pub(super) open: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
pub(super) enum Target {
    Ticket {
        kind: &'static str,
        id: String,
        label: String,
        space: Option<String>,
        status: String,
        done: Option<bool>,
        on_main: Option<bool>,
        state: &'static str,
    },
    Decision {
        kind: &'static str,
        id: String,
        label: String,
        space: Option<String>,
        handle: String,
        in_force: bool,
        state: &'static str,
    },
    /// A pull request, whose `status` is its work link's state; a target in another space; or a
    /// target of the note's space that reads as missing.
    Other {
        kind: Option<&'static str>,
        id: Option<String>,
        label: String,
        #[serde(skip_serializing_if = "Option::is_none")]
        url: Option<String>,
        space: Option<String>,
        status: Option<String>,
        done: Option<bool>,
        on_main: Option<bool>,
        state: Option<&'static str>,
    },
}

impl Target {
    pub(super) fn label(&self) -> &str {
        match self {
            Target::Ticket { label, .. }
            | Target::Decision { label, .. }
            | Target::Other { label, .. } => label,
        }
    }
}

impl From<NoteTarget> for Target {
    fn from(target: NoteTarget) -> Self {
        match target {
            NoteTarget::Ticket {
                id,
                label,
                status,
                done,
                on_main,
            } => Target::Ticket {
                kind: "ticket",
                id,
                label,
                space: None,
                status,
                done,
                on_main,
                state: "ok",
            },
            NoteTarget::Decision {
                id,
                label,
                in_force,
            } => Target::Decision {
                kind: "decision",
                id,
                handle: label.clone(),
                label,
                space: None,
                in_force,
                state: "ok",
            },
            NoteTarget::Pr {
                url,
                label,
                state,
                on_main,
            } => Target::Other {
                kind: Some("pr"),
                id: None,
                label,
                url: Some(url),
                space: None,
                status: state,
                done: None,
                on_main,
                state: None,
            },
            NoteTarget::Elsewhere {
                kind,
                space,
                id,
                label,
                state,
                status,
                done,
            } => Target::Other {
                kind: kind.map(|k| k.as_str()),
                id: Some(id),
                label,
                url: None,
                space: Some(space),
                status,
                done,
                on_main: None,
                state: Some(state.as_str()),
            },
            NoteTarget::Missing { kind, id, label } => Target::Other {
                kind: Some(kind.as_str()),
                id: Some(id),
                label,
                url: None,
                space: None,
                status: None,
                done: None,
                on_main: None,
                state: Some("missing"),
            },
        }
    }
}

impl From<NoteItem> for Item {
    fn from(item: NoteItem) -> Self {
        Item {
            kind: item.kind.name().map(str::to_owned),
            position: item.position,
            text: item.text,
            target: item.target.map(Target::from),
            open: item.open,
        }
    }
}

impl From<StatusNote> for Note {
    fn from(n: StatusNote) -> Self {
        Note {
            id: n.id,
            space: n.space,
            repository: n.repository,
            date: n.date,
            time_zone: n.time_zone,
            since: n.since,
            until: n.until,
            health: health(n.health),
            health_computed: health(n.health_computed),
            health_why: n.health_why,
            health_basis: n.health_basis.map(|b| b.as_str()),
            goals: n.goals.into_iter().map(Goal::from).collect(),
            headline: n.headline,
            body: n.body,
            items: n.items.into_iter().map(Item::from).collect(),
            corrects: n.corrects.map(NoteRef::from),
            corrected_by: n.corrected_by.map(NoteRef::from),
            corrected: n.corrected.into_iter().map(NoteRef::from).collect(),
            author: n.author,
            edited: None,
            deleted: n.deleted,
        }
    }
}

/// A line's label in Markdown, ` (<label>)`, and ` (answered)` on a `waits` line that no longer
/// waits.
pub(super) fn bullet(item: &Item) -> String {
    let label = item
        .target
        .as_ref()
        .map(|t| format!(" ({})", t.label()))
        .unwrap_or_default();
    let answered = if item.open == Some(false) {
        " (answered)"
    } else {
        ""
    };
    format!("- {}{label}{answered}", item.text)
}

impl Render for Note {
    /// The note as Markdown: the repository and day, the health with the computed one when the
    /// writer overrode it, the headline, one line per goal in focus, the body as written, and
    /// one heading per kind that has lines, with a bullet per line and `(answered)` on a `waits`
    /// line that no longer waits; the lines of a kind this version does not know come last, under
    /// a heading of their own.
    fn markdown(&self) -> String {
        let mut out = format!(
            "# {} · {}\n\nHealth: {}",
            self.repository.as_deref().unwrap_or("-"),
            self.date,
            self.health.or(self.health_basis).unwrap_or("none"),
        );
        if let Some(why) = &self.health_why {
            out.push_str(&format!(
                " (computed: {}; {why})",
                self.health_computed.unwrap_or("none")
            ));
        }
        out.push_str(&format!("\n\n{}\n", self.headline));
        if !self.goals.is_empty() {
            out.push('\n');
        }
        for goal in &self.goals {
            out.push_str(&format!(
                "{}. {} · {}\n",
                goal.position, goal.goal.label, goal.verdict
            ));
        }
        if !self.body.is_empty() {
            out.push_str(&format!("\n{}\n", self.body.trim_end()));
        }
        let known = |item: &Item| {
            HEADINGS
                .iter()
                .any(|(k, _)| item.kind.as_deref() == Some(*k))
        };
        let sections = HEADINGS
            .iter()
            .map(|&(kind, heading)| {
                let lines: Vec<&Item> = self
                    .items
                    .iter()
                    .filter(|i| i.kind.as_deref() == Some(kind))
                    .collect();
                (heading, lines)
            })
            .chain([(
                UNKNOWN_HEADING,
                self.items.iter().filter(|i| !known(i)).collect(),
            )]);
        for (heading, lines) in sections {
            if lines.is_empty() {
                continue;
            }
            out.push_str(&format!("\n## {heading}\n\n"));
            for line in lines {
                out.push_str(&bullet(line));
                out.push('\n');
            }
        }
        out
    }
}

/// One row of `nxs status list --index`.
#[derive(Debug, Serialize)]
pub struct IndexRow {
    id: String,
    space: String,
    repository: Option<String>,
    date: String,
    health: Option<&'static str>,
    health_computed: Option<&'static str>,
    headline: String,
    /// The note's `waits` lines still open.
    waiting: usize,
    corrected_by: Option<NoteRef>,
}

impl From<StatusNote> for IndexRow {
    fn from(n: StatusNote) -> Self {
        IndexRow {
            waiting: n
                .items
                .iter()
                .filter(|i| i.kind == ItemKind::Waits && i.open == Some(true))
                .count(),
            id: n.id,
            space: n.space,
            repository: n.repository,
            date: n.date,
            health: health(n.health),
            health_computed: health(n.health_computed),
            headline: n.headline,
            corrected_by: n.corrected_by.map(NoteRef::from),
        }
    }
}

impl IndexRow {
    /// `date · repository · health · headline · <n> waiting`.
    pub(super) fn line(&self) -> String {
        format!(
            "{} · {} · {} · {} · {} waiting\n",
            self.date,
            self.repository.as_deref().unwrap_or("-"),
            self.health.unwrap_or("none"),
            self.headline,
            self.waiting
        )
    }
}

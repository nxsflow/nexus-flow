//! `nxs status write <file | ->` (RFC 0007, "Writing a note", "Correcting a note"), through
//! `Engine::status_write`: reads a note in the draft's shape from a file or stdin, and prints the
//! note as stored, in the shape of "Reading notes". `repository`, `author`, `health_computed`,
//! `health_basis`, `goals`, `space`, `template` and every other key `nxs` writes are ignored in
//! the input, so what is stored is the store's. A line's place within its kind is its order in
//! `items`; its `position` is ignored. A target is named by `kind` and `id`, or by its `label`
//! (a ticket's key, a decision's handle), `url` for a pull request, and `space`, `id` and
//! `label` for a request, a goal or another repository's ticket, or, without a `space`, by its
//! key as `id`, `handle` or `label`, which `nxs` resolves in the other spaces the member holds
//! and labels with the key and title. `corrects` is a note's object id, or `{ "id" }` as a note
//! prints it. When the local copy holds another note of the day that
//! no note corrects, stderr warns, and the note is written all the same.

use std::io::Read;
use std::path::Path;

use clap::Args;
use nexus_flow_facade::{
    DataDirError, Elsewhere, ElsewhereKind, Health, ItemKind, NewItem, NewStatusNote, NewTarget,
    NoteItem, NoteTarget, Options, StatusNote,
};
use serde::{Deserialize, Serialize};

use super::draft::{health, Goal, HEADINGS};
use crate::block_on::block_on;
use crate::error::{CliError, Kind};
use crate::output::Render;

/// The arguments of `nxs status write`.
#[derive(Debug, Args)]
pub struct WriteArgs {
    /// The note as JSON in the draft's shape: a file, or `-` for stdin.
    #[arg(value_name = "file | -")]
    input: String,
}

/// Writes the note `args` names; returns it as printed, and the warning for stderr, if any.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: WriteArgs,
    stdin: &mut dyn Read,
) -> Result<(Note, Option<String>), CliError> {
    let text = if args.input == "-" {
        let mut text = String::new();
        stdin.read_to_string(&mut text).map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("stdin cannot be read as UTF-8 text: {e}"),
        })?;
        text
    } else {
        std::fs::read_to_string(dir.join(&args.input)).map_err(|e| CliError {
            kind: Kind::Io,
            msg: format!("{} cannot be read: {e}", args.input),
        })?
    };
    let input: Input = serde_json::from_str(&text)
        .map_err(|e| invalid(format!("the note is not JSON in the draft's shape: {e}")))?;
    let new = input.into_new()?;
    let engine = crate::run_as::engine(dir, options)?;
    let written = block_on(engine.status_write(new))?;
    let warning = (!written.same_day.is_empty()).then(|| {
        format!(
            "the local copy already holds a note of {} that no note corrects: {}; both are kept",
            written.note.date,
            written.same_day.join(", ")
        )
    });
    Ok((Note::from(written.note), warning))
}

fn invalid(msg: String) -> CliError {
    CliError {
        kind: Kind::Validation,
        msg,
    }
}

/// The input `nxs status write` reads: the draft's shape, of which only what the writer gives
/// is read.
#[derive(Debug, Deserialize)]
struct Input {
    date: String,
    time_zone: String,
    since: String,
    until: String,
    #[serde(default)]
    health: Option<String>,
    #[serde(default)]
    health_why: Option<String>,
    #[serde(default)]
    headline: String,
    #[serde(default)]
    body: String,
    #[serde(default)]
    items: Vec<InputItem>,
    #[serde(default)]
    corrects: Option<Corrects>,
}

#[derive(Debug, Deserialize)]
#[serde(untagged)]
enum Corrects {
    Id(String),
    Note { id: String },
}

#[derive(Debug, Deserialize)]
struct InputItem {
    kind: String,
    #[serde(default)]
    text: String,
    #[serde(default)]
    target: Option<InputTarget>,
}

#[derive(Debug, Deserialize)]
struct InputTarget {
    kind: String,
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    label: Option<String>,
    #[serde(default)]
    handle: Option<String>,
    #[serde(default)]
    url: Option<String>,
    #[serde(default)]
    space: Option<String>,
}

impl Input {
    fn into_new(self) -> Result<NewStatusNote, CliError> {
        let health = match self.health.as_deref() {
            None => None,
            Some("on_track") => Some(Health::OnTrack),
            Some("at_risk") => Some(Health::AtRisk),
            Some("off_track") => Some(Health::OffTrack),
            Some(other) => {
                return Err(invalid(format!(
                    "health is on_track, at_risk, off_track or null, not {other}"
                )))
            }
        };
        let items = self
            .items
            .into_iter()
            .enumerate()
            .map(|(i, item)| item.into_new(i))
            .collect::<Result<_, _>>()?;
        Ok(NewStatusNote {
            date: self.date,
            time_zone: self.time_zone,
            since: self.since,
            until: self.until,
            health,
            health_why: self.health_why,
            headline: self.headline,
            body: self.body,
            items,
            corrects: self.corrects.map(|c| match c {
                Corrects::Id(id) | Corrects::Note { id } => id,
            }),
        })
    }
}

impl InputItem {
    fn into_new(self, i: usize) -> Result<NewItem, CliError> {
        let kind = match self.kind.as_str() {
            "changed" => ItemKind::Changed,
            "works" => ItemKind::Works,
            "waits" => ItemKind::Waits,
            "decided" => ItemKind::Decided,
            "blocked" => ItemKind::Blocked,
            other => {
                return Err(invalid(format!(
                    "items[{i}].kind is changed, works, waits, decided or blocked, not {other}"
                )))
            }
        };
        let target = match self.target {
            None => None,
            Some(t) => Some(t.into_new(i)?),
        };
        Ok(NewItem {
            kind,
            text: self.text,
            target,
        })
    }
}

impl InputTarget {
    fn into_new(self, i: usize) -> Result<NewTarget, CliError> {
        let missing = |what: &str| invalid(format!("items[{i}].target needs {what}"));
        let elsewhere = |kind, t: InputTarget| -> Result<NewTarget, CliError> {
            match (t.space, t.id, t.label) {
                (Some(space), Some(id), Some(label)) => Ok(NewTarget::Elsewhere(Elsewhere {
                    kind,
                    space,
                    id,
                    label,
                })),
                (None, id, label) => id
                    .or(t.handle)
                    .or(label)
                    .map(|key| NewTarget::ElsewhereKey { kind, key })
                    .ok_or_else(|| missing("its space, id and label, or a key")),
                _ => Err(missing("its space, id and label, or a key")),
            }
        };
        match self.kind.as_str() {
            "ticket" => self
                .id
                .or(self.label)
                .map(NewTarget::Ticket)
                .ok_or_else(|| missing("an id or a key as label")),
            "decision" => self
                .id
                .or(self.handle)
                .or(self.label)
                .map(NewTarget::Decision)
                .ok_or_else(|| missing("an id or a handle")),
            "pr" => self.url.map(NewTarget::Pr).ok_or_else(|| missing("a url")),
            "request" => elsewhere(ElsewhereKind::Request, self),
            "goal" => elsewhere(ElsewhereKind::Goal, self),
            "remote_ticket" => elsewhere(ElsewhereKind::RemoteTicket, self),
            other => Err(invalid(format!(
                "items[{i}].target.kind is ticket, decision, pr, request, goal or remote_ticket, \
                 not {other}"
            ))),
        }
    }
}

/// A note as `nxs status write` prints it, as `nxs status show` does.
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
    edited: bool,
    deleted: bool,
}

#[derive(Debug, Serialize)]
struct NoteRef {
    id: String,
    headline: String,
}

#[derive(Debug, Serialize)]
struct Item {
    kind: &'static str,
    position: u32,
    text: String,
    target: Option<Target>,
    open: Option<bool>,
}

#[derive(Debug, Serialize)]
#[serde(untagged)]
enum Target {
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
    /// A pull request, or a target in another space, whose current state `nxs status write`
    /// does not read.
    Other {
        kind: &'static str,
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
    fn label(&self) -> &str {
        match self {
            Target::Ticket { label, .. }
            | Target::Decision { label, .. }
            | Target::Other { label, .. } => label,
        }
    }
}

impl From<NoteItem> for Item {
    fn from(item: NoteItem) -> Self {
        let waits = item.kind == ItemKind::Waits;
        let (target, open) = match item.target {
            None => (None, None),
            Some(NoteTarget::Ticket {
                id,
                label,
                status,
                done,
                on_main,
            }) => {
                let open = waits.then(|| status != "closed");
                let target = Target::Ticket {
                    kind: "ticket",
                    id,
                    label,
                    space: None,
                    status,
                    done,
                    on_main,
                    state: "ok",
                };
                (Some(target), open)
            }
            Some(NoteTarget::Decision {
                id,
                label,
                in_force,
            }) => {
                let target = Target::Decision {
                    kind: "decision",
                    id,
                    handle: label.clone(),
                    label,
                    space: None,
                    in_force,
                    state: "ok",
                };
                (Some(target), waits.then_some(false))
            }
            Some(NoteTarget::Pr { url, label, .. }) => {
                let target = Target::Other {
                    kind: "pr",
                    id: None,
                    label,
                    url: Some(url),
                    space: None,
                    status: None,
                    done: None,
                    on_main: None,
                    state: None,
                };
                (Some(target), None)
            }
            Some(NoteTarget::Missing { kind, id, label }) => {
                let target = Target::Other {
                    kind: kind.as_str(),
                    id: Some(id),
                    label,
                    url: None,
                    space: None,
                    status: None,
                    done: None,
                    on_main: None,
                    state: Some("missing"),
                };
                (Some(target), None)
            }
            Some(NoteTarget::Elsewhere { target: e, .. }) => {
                let target = Target::Other {
                    kind: e.kind.as_str(),
                    id: Some(e.id),
                    label: e.label,
                    url: None,
                    space: Some(e.space),
                    status: None,
                    done: None,
                    on_main: None,
                    state: None,
                };
                (Some(target), None)
            }
        };
        Item {
            kind: item.kind.as_str(),
            position: item.position,
            text: item.text,
            target,
            open,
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
            corrects: n.corrects.map(|c| NoteRef {
                id: c.id,
                headline: c.headline,
            }),
            corrected_by: None,
            corrected: Vec::new(),
            author: n.author,
            edited: false,
            deleted: false,
        }
    }
}

impl Render for Note {
    /// The note as Markdown: the repository and day, the health with the computed one when the
    /// writer overrode it, the headline, one line per goal in focus, the body as written, and
    /// one heading per kind that has lines, with a bullet per line and `(answered)` on a `waits`
    /// line that no longer waits.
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
        for (kind, heading) in HEADINGS {
            let lines: Vec<&Item> = self.items.iter().filter(|i| i.kind == kind).collect();
            if lines.is_empty() {
                continue;
            }
            out.push_str(&format!("\n## {heading}\n\n"));
            for line in lines {
                let label = line
                    .target
                    .as_ref()
                    .map(|t| format!(" ({})", t.label()))
                    .unwrap_or_default();
                let answered = if line.open == Some(false) {
                    " (answered)"
                } else {
                    ""
                };
                out.push_str(&format!("- {}{label}{answered}\n", line.text));
            }
        }
        out
    }
}

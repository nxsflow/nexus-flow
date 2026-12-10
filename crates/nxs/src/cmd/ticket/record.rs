//! A ticket as `nxs ticket list` prints it ([`Row`]) and as `nxs ticket show` prints it
//! ([`Record`]) (RFC 0002, "Commands, JSON and the seam"): the fields of a ticket in `list`, then
//! those `show` adds, in the RFC's order, with snake_case keys, `[]` for an empty list and
//! `null` for an unset value, so every record has the same keys. The Markdown gives a heading, the fields that are set, the texts below, and the notes
//! oldest first, each as `nxs ticket note` prints it ([`NoteRow`]). In a terminal, `show`
//! prints a page for a person ([`show`]).

use nexus_flow_facade::{Edge, Holder, Note, Ticket};
use serde::Serialize;

use crate::output::{Render, Style};

mod done;
mod show;

pub(super) use done::line;
pub use done::{Done, Noted, Verb};

/// A ticket as `list` prints it: the first keys of `show`'s record.
#[derive(Debug, Serialize)]
pub struct Row {
    pub(super) id: String,
    pub(super) key: String,
    #[serde(rename = "type")]
    pub(super) kind: String,
    pub(super) title: String,
    pub(super) status: String,
    resolution: Option<String>,
    pub(super) priority: Option<i64>,
    pub(super) assignee: Option<HolderRow>,
    pub(super) parent: Option<String>,
    pub(super) labels: Vec<String>,
    pub(super) due: Option<String>,
    defer_until: Option<String>,
    created_at: Option<String>,
    updated_at: Option<String>,
    closed_at: Option<String>,
    archived_at: Option<String>,
    pub(super) request: Option<RequestRow>,
    ready: Option<bool>,
    pub(super) blocked: Option<bool>,
    pub(super) deferred: Option<bool>,
    done: Option<bool>,
    on_main: Option<bool>,
    focus: Option<String>,
    focus_goal: Option<FocusGoalRow>,
    flags: Vec<String>,
}

/// A ticket as `show` prints it: the keys of [`Row`], then those `show` adds.
#[derive(Debug, Serialize)]
pub struct Record {
    #[serde(flatten)]
    row: Row,
    description: String,
    design: String,
    completion_criterion: String,
    closing_comment: Option<String>,
    replaced_by: Option<String>,
    replaces: Vec<String>,
    deps: Vec<EdgeRow>,
    dependents: Vec<EdgeRow>,
    children: Vec<String>,
    contributes_to: Vec<String>,
    mentions: Vec<String>,
    mentioned_by: Vec<String>,
    notes: Vec<NoteRow>,
    work: Vec<WorkRow>,
    references: Vec<ReferenceRow>,
}

#[derive(Debug, Serialize)]
pub(super) struct HolderRow {
    kind: String,
    id: String,
    role: Option<String>,
}

#[derive(Debug, Serialize)]
pub(super) struct RequestRow {
    id: String,
    key: Option<String>,
    relation: Option<String>,
    status: Option<String>,
}

#[derive(Debug, Serialize)]
struct FocusGoalRow {
    id: String,
    key: String,
    title: String,
    position: i64,
}

#[derive(Debug, Serialize)]
struct EdgeRow {
    key: String,
    status: String,
    done: Option<bool>,
    on_main: Option<bool>,
}

/// A note as `show` lists it and `nxs ticket note` prints it.
#[derive(Debug, Serialize)]
pub struct NoteRow {
    id: String,
    body: String,
    reply_to: Option<String>,
    created_at: Option<String>,
    created_by: Option<String>,
}

impl From<Note> for NoteRow {
    fn from(n: Note) -> Self {
        NoteRow {
            id: n.id,
            body: n.body,
            reply_to: n.reply_to,
            created_at: n.created_at,
            created_by: n.created_by,
        }
    }
}

impl Render for NoteRow {
    /// `### <created_at> · <created_by>`, its id and the note it answers, then its text.
    fn markdown(&self) -> String {
        let unset = |value: &Option<String>| value.clone().unwrap_or_else(|| "-".to_owned());
        let mut text = format!(
            "### {} · {}\n\n- Id: {}\n",
            unset(&self.created_at),
            unset(&self.created_by),
            self.id
        );
        if let Some(reply_to) = &self.reply_to {
            text.push_str(&format!("- Reply to: {reply_to}\n"));
        }
        text.push_str(&format!("\n{}\n", self.body.trim_end()));
        text
    }
}

#[derive(Debug, Serialize)]
struct WorkRow {
    kind: String,
    url: Option<String>,
    branch: Option<String>,
    state: Option<String>,
    commit: Option<String>,
    on_main: Option<bool>,
    created_at: Option<String>,
}

impl WorkRow {
    /// `<kind> <url or branch>`, then what else is recorded, in parentheses: the state, the
    /// branch of a PR, and the commit.
    fn line(&self) -> String {
        let mut line = format!("{} ", self.kind);
        line.push_str(self.url.as_deref().or(self.branch.as_deref()).unwrap_or(""));
        let mut more = Vec::new();
        if let Some(state) = &self.state {
            more.push(state.clone());
        }
        if let (Some(_), Some(branch)) = (&self.url, &self.branch) {
            more.push(format!("branch {branch}"));
        }
        if let Some(commit) = &self.commit {
            more.push(format!("commit {commit}"));
        }
        if !more.is_empty() {
            line.push_str(&format!(" ({})", more.join(", ")));
        }
        line
    }
}

#[derive(Debug, Serialize)]
struct ReferenceRow {
    kind: String,
    space: String,
    id: String,
    label: Option<String>,
    state: String,
    /// `goal_status` and `current`, for a reference to a goal only (RFC 0005).
    #[serde(flatten)]
    goal: Option<GoalRow>,
}

/// What a reference to a goal adds: the goal's status, `null` for a reader who cannot resolve
/// it, and whether its space is the coordination space `nexus-flow.toml` names.
#[derive(Debug, Serialize)]
struct GoalRow {
    goal_status: Option<String>,
    current: bool,
}

impl ReferenceRow {
    /// `<kind> <label> (<state>)`, with `<space id>/<object id>` for a reference without a label.
    /// A reference to a goal adds its status after the state when the reader resolves it, and
    /// `not current` when its space is not the current coordination space.
    fn line(&self) -> String {
        let named = match &self.label {
            Some(label) => label.clone(),
            None => format!("{}/{}", self.space, self.id),
        };
        let mut about = vec![self.state.as_str()];
        if let Some(goal) = &self.goal {
            about.extend(goal.goal_status.as_deref());
            if !goal.current {
                about.push("not current");
            }
        }
        format!("{} {named} ({})", self.kind, about.join(", "))
    }
}

impl HolderRow {
    /// Who holds the ticket, as a person reads it: the holder's role when it has one, else its
    /// id.
    pub(super) fn name(&self) -> &str {
        self.role.as_deref().unwrap_or(&self.id)
    }
}

fn holder(h: Holder) -> HolderRow {
    HolderRow {
        kind: h.kind,
        id: h.id,
        role: h.role,
    }
}

fn edges(list: Vec<Edge>) -> Vec<EdgeRow> {
    list.into_iter()
        .map(|e| EdgeRow {
            key: e.key,
            status: e.status,
            done: e.done,
            on_main: e.on_main,
        })
        .collect()
}

impl From<&Ticket> for Row {
    fn from(t: &Ticket) -> Self {
        let d = &t.derived;
        Row {
            id: t.id.clone(),
            key: t.key.clone(),
            kind: t.kind.clone(),
            title: t.title.clone(),
            status: t.status.clone(),
            resolution: t.resolution.clone(),
            priority: t.priority,
            assignee: t.assignee.clone().map(holder),
            parent: t.parent.clone(),
            labels: t.labels.clone(),
            due: t.due.clone(),
            defer_until: t.defer_until.clone(),
            created_at: t.created_at.clone(),
            updated_at: t.updated_at.clone(),
            closed_at: t.closed_at.clone(),
            archived_at: t.archived_at.clone(),
            request: t.request.clone().map(|r| RequestRow {
                id: r.id,
                key: r.key,
                relation: r.relation,
                status: r.status,
            }),
            ready: d.ready,
            blocked: d.blocked,
            deferred: d.deferred,
            done: d.done,
            on_main: d.on_main,
            focus: d.focus.map(|f| f.as_str().to_owned()),
            focus_goal: d.focus_goal.clone().map(|g| FocusGoalRow {
                id: g.id,
                key: g.key,
                title: g.title,
                position: g.position,
            }),
            flags: d.flags.clone(),
        }
    }
}

impl From<Ticket> for Record {
    fn from(t: Ticket) -> Self {
        Record {
            row: Row::from(&t),
            description: t.description,
            design: t.design,
            completion_criterion: t.completion_criterion,
            closing_comment: t.closing_comment,
            replaced_by: t.replaced_by,
            replaces: t.replaces,
            deps: edges(t.deps),
            dependents: edges(t.dependents),
            children: t.children,
            contributes_to: t.contributes_to,
            mentions: t.mentions,
            mentioned_by: t.mentioned_by,
            notes: t.notes.into_iter().map(NoteRow::from).collect(),
            work: t
                .work
                .into_iter()
                .map(|w| WorkRow {
                    kind: w.kind,
                    url: w.url,
                    branch: w.branch,
                    state: w.state,
                    commit: w.commit,
                    on_main: w.on_main,
                    created_at: w.created_at,
                })
                .collect(),
            references: t
                .references
                .into_iter()
                .map(|r| ReferenceRow {
                    kind: r.kind,
                    space: r.space,
                    id: r.id,
                    label: r.label,
                    state: r.state,
                    goal: r.goal.map(|g| GoalRow {
                        goal_status: g.status,
                        current: g.current,
                    }),
                })
                .collect(),
        }
    }
}

impl Render for Record {
    /// The ticket as a page for a person: header, title, fields, texts, relations and notes.
    fn pretty(&self, style: &Style) -> String {
        show::screen(self, style)
    }

    /// `# <key> · <type> · <title>`, a list of the fields that are set, the description, design,
    /// completion criterion and closing comment under headings of their own when they are not
    /// empty, the work links, one line each, under `## Work`, the references, one line each,
    /// under `## References`, and the notes, oldest first, under `## Notes`, each
    /// when there are any.
    fn markdown(&self) -> String {
        let mut text = format!(
            "# {} · {} · {}\n\n- Status: {}\n",
            self.row.key, self.row.kind, self.row.title, self.row.status
        );
        let mut line = |name: &str, value: Option<String>| {
            if let Some(value) = value {
                text.push_str(&format!("- {name}: {value}\n"));
            }
        };
        let list = |items: &[String]| (!items.is_empty()).then(|| items.join(", "));
        line("Resolution", self.row.resolution.clone());
        line("Replaced by", self.replaced_by.clone());
        line("Priority", self.row.priority.map(|p| format!("P{p}")));
        line(
            "Assignee",
            self.row.assignee.as_ref().map(|h| match &h.role {
                Some(role) => format!("{} {} ({role})", h.kind, h.id),
                None => format!("{} {}", h.kind, h.id),
            }),
        );
        line("Parent", self.row.parent.clone());
        let deps: Vec<String> = self
            .deps
            .iter()
            .map(|e| format!("{} ({})", e.key, e.status))
            .collect();
        line("Depends on", list(&deps));
        line("Contributes to", list(&self.contributes_to));
        line("Mentions", list(&self.mentions));
        line("Mentioned by", list(&self.mentioned_by));
        line("Children", list(&self.children));
        line("Labels", list(&self.row.labels));
        line("Due", self.row.due.clone());
        line("Defer until", self.row.defer_until.clone());
        line("Closed", self.row.closed_at.clone());
        line("Archived", self.row.archived_at.clone());
        line("Created", self.row.created_at.clone());
        line("Updated", self.row.updated_at.clone());
        line("Id", Some(self.row.id.clone()));
        for (heading, body) in [
            ("Description", &self.description),
            ("Design", &self.design),
            ("Completion criterion", &self.completion_criterion),
            (
                "Closing comment",
                self.closing_comment.as_ref().unwrap_or(&String::new()),
            ),
        ] {
            if !body.trim().is_empty() {
                text.push_str(&format!("\n## {heading}\n\n{}\n", body.trim_end()));
            }
        }
        if !self.work.is_empty() {
            text.push_str("\n## Work\n\n");
            for w in &self.work {
                text.push_str(&format!("- {}\n", w.line()));
            }
        }
        if !self.references.is_empty() {
            text.push_str("\n## References\n\n");
            for r in &self.references {
                text.push_str(&format!("- {}\n", r.line()));
            }
        }
        if !self.notes.is_empty() {
            let notes: Vec<String> = self.notes.iter().map(NoteRow::markdown).collect();
            text.push_str(&format!("\n## Notes\n\n{}", notes.join("\n")));
        }
        text
    }
}

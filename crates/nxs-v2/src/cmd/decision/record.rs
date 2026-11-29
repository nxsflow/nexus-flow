//! A decision in full as `nxs decision add`, `show` and `list --full` print it (RFC 0003,
//! "Reading decisions"): JSON with the RFC's fields in its order, and Markdown as a file in
//! `factory/decisions/` reads.

use nexus_flow_seam::{Decision, Linked};
use serde::Serialize;

use crate::output::Render;

/// A decision in full, as RFC 0003, "Reading decisions", prints it.
#[derive(Debug, Serialize)]
pub struct Full {
    id: String,
    handle: String,
    date: String,
    tickets: String,
    subjects: Vec<SubjectRow>,
    title: String,
    decided_by: String,
    why: String,
    instead_of: String,
    topics: Vec<String>,
    body: String,
    supersedes: Vec<LinkedRow>,
    superseded_by: Vec<LinkedRow>,
    in_force: bool,
    pr: Option<String>,
    on_main: Option<bool>,
    author: String,
    edited: bool,
    deleted: bool,
}

#[derive(Debug, Serialize)]
struct SubjectRow {
    label: String,
    kind: &'static str,
    space: Option<String>,
    object: Option<String>,
    status: Option<String>,
}

#[derive(Debug, Serialize)]
struct LinkedRow {
    id: String,
    handle: String,
}

fn linked(list: Vec<Linked>) -> Vec<LinkedRow> {
    list.into_iter()
        .map(|l| LinkedRow {
            id: l.id,
            handle: l.handle,
        })
        .collect()
}

impl From<Decision> for Full {
    fn from(d: Decision) -> Self {
        Full {
            id: d.id,
            handle: d.handle,
            date: d.date,
            tickets: d.tickets,
            subjects: d
                .subjects
                .into_iter()
                .map(|s| SubjectRow {
                    label: s.label,
                    kind: s.kind.as_str(),
                    space: s.space,
                    object: s.object,
                    status: s.status,
                })
                .collect(),
            title: d.title,
            decided_by: d.decided_by,
            why: d.why,
            instead_of: d.instead_of,
            topics: d.topics,
            body: d.body,
            supersedes: linked(d.supersedes),
            superseded_by: linked(d.superseded_by),
            in_force: d.in_force,
            pr: d.pr,
            on_main: d.on_main,
            author: d.author,
            edited: d.edited,
            deleted: d.deleted,
        }
    }
}

impl Render for Full {
    /// The decision as a file in `factory/decisions/` reads: heading, fields and body, then
    /// `> Superseded by …` when it is superseded and `> Not yet on main (<pr>)` when it is
    /// known not to be on main.
    fn markdown(&self) -> String {
        let mut text = format!(
            "# {} · {} · {}\n\n- Decided by: {}\n- Why: {}\n- Instead of: {}\n- Topics: {}\n",
            self.date,
            self.tickets,
            self.title,
            self.decided_by,
            self.why,
            self.instead_of,
            self.topics.join(", ")
        );
        let handles = |list: &[LinkedRow]| {
            list.iter()
                .map(|l| l.handle.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        };
        if !self.supersedes.is_empty() {
            text.push_str(&format!("- Supersedes: {}\n", handles(&self.supersedes)));
        }
        if !self.body.trim().is_empty() {
            text.push('\n');
            text.push_str(self.body.trim_end());
            text.push('\n');
        }
        if !self.superseded_by.is_empty() {
            text.push_str(&format!(
                "\n> Superseded by {}\n",
                handles(&self.superseded_by)
            ));
        }
        if let (Some(false), Some(pr)) = (self.on_main, &self.pr) {
            text.push_str(&format!("\n> Not yet on main ({pr})\n"));
        }
        text
    }
}

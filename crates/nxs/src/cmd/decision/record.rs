//! What `nxs decision` prints (RFC 0003, "Reading decisions"): a decision in full as `add`,
//! `show` and `list --full` print it, as JSON with the RFC's fields in its order and as Markdown
//! the way a file in `factory/decisions/` reads ([`Full`]); an index line as `list` prints it, as
//! JSON with the first eight of those fields and as the line `cargo xtask decisions --index`
//! prints with the decision's key at its end ([`Line`]); and a list of either ([`List`]).

use nexus_flow_facade::{Decision, DecisionIndexLine, Linked};
use serde::Serialize;

use crate::output::{Render, Style};

mod pretty;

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
    edited: Option<bool>,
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

    /// The decision as a page (NXS-332, card B6).
    fn pretty(&self, style: &Style) -> String {
        pretty::page(self, style)
    }
}

/// A decision `nxs decision add` wrote: in JSON and Markdown the decision in full, and for a
/// person one line, `✓ Recorded <handle>`.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Recorded(pub Full);

impl Render for Recorded {
    fn markdown(&self) -> String {
        self.0.markdown()
    }

    fn pretty(&self, style: &Style) -> String {
        format!("{} Recorded {}\n", style.ok("✓"), self.0.handle)
    }
}

/// One index line, as RFC 0003, "Reading decisions", prints it: the first eight fields of the
/// decision in full.
#[derive(Debug, Serialize)]
pub struct Line {
    id: String,
    handle: String,
    date: String,
    tickets: String,
    title: String,
    in_force: bool,
    on_main: Option<bool>,
    superseded_by: Vec<LinkedRow>,
    /// The key the Markdown line ends with: the handle, or the object id where the local copy
    /// holds another decision of the same handle.
    #[serde(skip)]
    key: String,
}

impl Line {
    /// The index line `line`, whose Markdown ends with its handle, or with its object id when
    /// `shared`.
    pub fn new(line: DecisionIndexLine, shared: bool) -> Line {
        Line {
            key: if shared {
                line.id.clone()
            } else {
                line.handle.clone()
            },
            id: line.id,
            handle: line.handle,
            date: line.date,
            tickets: line.tickets,
            title: line.title,
            in_force: line.in_force,
            on_main: line.on_main,
            superseded_by: linked(line.superseded_by),
        }
    }
}

impl Render for Line {
    /// `date · tickets · title`, then ` · superseded by <handles>` when it is superseded and
    /// ` · not yet on main` when it is known not to be, and ` · <handle or id>` last.
    fn markdown(&self) -> String {
        let mut text = format!("{} · {} · {}", self.date, self.tickets, self.title);
        if !self.superseded_by.is_empty() {
            text.push_str(" · superseded by ");
            text.push_str(&handles(&self.superseded_by));
        }
        if self.on_main == Some(false) {
            text.push_str(" · not yet on main");
        }
        text.push_str(" · ");
        text.push_str(&self.key);
        text.push('\n');
        text
    }
}

/// What `nxs decision list` prints: `{ "decisions": [ … ] }` in JSON, and in Markdown the index
/// lines one per line, or the decisions in full separated by a blank line.
#[derive(Debug, Serialize)]
pub struct List<T> {
    pub decisions: Vec<T>,
}

/// What separates two decisions in a list's Markdown, and how a list of them prints for a
/// person.
pub trait Gap: Sized {
    const GAP: &'static str;

    /// The decisions `list` as a screen for a person.
    fn screen(list: &[Self], style: &Style) -> String;
}

impl Gap for Full {
    /// A blank line, as `cargo xtask decisions` separates decisions in full.
    const GAP: &'static str = "\n";

    /// Each decision as a page, separated by a rule.
    fn screen(list: &[Self], style: &Style) -> String {
        pretty::pages(list, style)
    }
}

impl Gap for Line {
    const GAP: &'static str = "";

    /// The index under "Decisions in force (n)", the superseded decisions in a group of their own.
    fn screen(list: &[Self], style: &Style) -> String {
        pretty::index(list, style)
    }
}

impl<T: Render + Gap> Render for List<T> {
    fn markdown(&self) -> String {
        let blocks: Vec<String> = self.decisions.iter().map(Render::markdown).collect();
        blocks.join(T::GAP)
    }

    fn pretty(&self, style: &Style) -> String {
        T::screen(&self.decisions, style)
    }
}

fn handles(list: &[LinkedRow]) -> String {
    list.iter()
        .map(|l| l.handle.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

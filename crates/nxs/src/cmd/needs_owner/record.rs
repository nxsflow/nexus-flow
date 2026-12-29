//! An entry as `nxs needs-owner list` and `show` print it (RFC 0014, "Commands", JSON): the keys
//! in the order the RFC lists them, the repository as `nxs repository list` prints one, members
//! as RFC 0013's `Person`; `show` adds `thread` and `check`, which is `null` until the board
//! records checks.

use nexus_flow_facade::{BoardDetail, BoardEntry, BoardReply, EntryGoal, Held, Person};
use serde::Serialize;

use crate::cmd::repository::Row as RepositoryRow;
use crate::output::Render;

/// A member, by its tag and role, never its member id.
#[derive(Debug, Serialize)]
pub struct PersonRow {
    kind: String,
    name: Option<String>,
    role: Option<String>,
}

impl From<Person> for PersonRow {
    fn from(person: Person) -> Self {
        PersonRow {
            kind: person.kind,
            name: person.name,
            role: person.role,
        }
    }
}

impl PersonRow {
    fn text(&self) -> String {
        match (&self.name, &self.role) {
            (Some(name), Some(role)) => format!("{name} ({role})"),
            (Some(name), None) => name.clone(),
            (None, Some(role)) => role.clone(),
            (None, None) => self.kind.clone(),
        }
    }
}

/// The goal an entry serves.
#[derive(Debug, Serialize)]
pub struct GoalRow {
    key: String,
    title: String,
    position: Option<u32>,
    target_date: Option<String>,
    space: &'static str,
    source: &'static str,
}

impl From<EntryGoal> for GoalRow {
    fn from(goal: EntryGoal) -> Self {
        GoalRow {
            key: goal.key,
            title: goal.title,
            position: goal.position,
            target_date: goal.target_date,
            space: goal.space.as_str(),
            source: goal.source.as_str(),
        }
    }
}

/// Why an entry is held, and the entries that hold it.
#[derive(Debug, Serialize)]
pub struct HeldRow {
    reason: &'static str,
    entries: Vec<String>,
}

impl From<Held> for HeldRow {
    fn from(held: Held) -> Self {
        HeldRow {
            reason: held.reason.as_str(),
            entries: held.entries,
        }
    }
}

/// One entry, with its keys in the order RFC 0014 lists them.
#[derive(Debug, Serialize)]
pub struct Row {
    id: String,
    key: String,
    kind: &'static str,
    repository: RepositoryRow,
    pr: Option<i64>,
    head: Option<String>,
    first_head: Option<String>,
    changed: bool,
    ticket: Option<String>,
    ticket_priority: Option<i64>,
    url: Option<String>,
    link: Option<String>,
    entry_link: Option<String>,
    summary: String,
    goal: Option<GoalRow>,
    priority: i64,
    state: &'static str,
    turn: Option<&'static str>,
    shown: bool,
    held: Option<HeldRow>,
    code: bool,
    expedite: bool,
    waiting_since: Option<String>,
    replies: u32,
    chat: Option<String>,
    created_at: String,
    created_by: PersonRow,
    state_at: Option<String>,
    state_by: Option<PersonRow>,
    conflict: bool,
}

impl From<BoardEntry> for Row {
    fn from(entry: BoardEntry) -> Self {
        Row {
            id: entry.id,
            key: entry.key,
            kind: entry.kind.as_str(),
            repository: entry.repository.into(),
            pr: entry.pr,
            head: entry.head,
            first_head: entry.first_head,
            changed: entry.changed,
            ticket: entry.ticket,
            ticket_priority: entry.ticket_priority,
            url: entry.url,
            link: entry.link,
            entry_link: entry.entry_link,
            summary: entry.summary,
            goal: entry.goal.map(GoalRow::from),
            priority: entry.priority,
            state: entry.state.as_str(),
            turn: entry.turn.map(|t| t.as_str()),
            shown: entry.shown,
            held: entry.held.map(HeldRow::from),
            code: entry.code,
            expedite: entry.expedite,
            waiting_since: entry.waiting_since,
            replies: entry.replies,
            chat: entry.chat,
            created_at: entry.created_at,
            created_by: entry.created_by.into(),
            state_at: entry.state_at,
            state_by: entry.state_by.map(PersonRow::from),
            conflict: entry.conflict,
        }
    }
}

impl Row {
    /// The entry in one line: key, priority, state and turn, repository, and summary.
    pub(crate) fn line(&self) -> String {
        let turn = self
            .turn
            .map(|t| format!(", {t}'s turn"))
            .unwrap_or_default();
        format!(
            "{} · P{} · {}{turn} · {} · {}",
            self.key, self.priority, self.state, self.repository.name, self.summary
        )
    }

    fn fields(&self) -> String {
        let mut text = String::new();
        let mut line = |name: &str, value: Option<String>| {
            if let Some(value) = value {
                text.push_str(&format!("- {name}: {value}\n"));
            }
        };
        line("Kind", Some(self.kind.to_owned()));
        line("State", Some(self.state.to_owned()));
        line("Turn", self.turn.map(str::to_owned));
        line("Priority", Some(format!("P{}", self.priority)));
        line("Repository", Some(self.repository.name.clone()));
        line("PR", self.pr.map(|pr| format!("#{pr}")));
        line("Ticket", self.ticket.clone());
        line(
            "Ticket priority",
            self.ticket_priority.map(|p| format!("P{p}")),
        );
        line("URL", self.url.clone());
        line("Link", self.link.clone());
        line("Entry link", self.entry_link.clone());
        line(
            "Goal",
            self.goal
                .as_ref()
                .map(|g| format!("{} · {}", g.key, g.title)),
        );
        line("Waiting since", self.waiting_since.clone());
        line("Chat", self.chat.clone());
        line(
            "Posted",
            Some(format!("{} by {}", self.created_at, self.created_by.text())),
        );
        line(
            "State set",
            self.state_at.as_ref().map(|at| match &self.state_by {
                Some(by) => format!("{at} by {}", by.text()),
                None => at.clone(),
            }),
        );
        line("Replies", Some(self.replies.to_string()));
        line("Id", Some(self.id.clone()));
        text
    }
}

/// What `nxs needs-owner list` prints.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Listed(pub Vec<Row>);

impl From<Vec<BoardEntry>> for Listed {
    fn from(entries: Vec<BoardEntry>) -> Self {
        Listed(entries.into_iter().map(Row::from).collect())
    }
}

impl Render for Listed {
    fn markdown(&self) -> String {
        if self.0.is_empty() {
            return "Nothing needs the owner.\n".to_owned();
        }
        self.0
            .iter()
            .map(|row| format!("- {}\n", row.line()))
            .collect()
    }
}

/// One thread item.
#[derive(Debug, Serialize)]
pub struct Reply {
    id: String,
    kind: &'static str,
    body: String,
    side: &'static str,
    author: PersonRow,
    at: String,
}

impl From<BoardReply> for Reply {
    fn from(reply: BoardReply) -> Self {
        Reply {
            id: reply.id,
            kind: reply.kind.as_str(),
            body: reply.body,
            side: reply.side.as_str(),
            author: reply.author.into(),
            at: reply.at,
        }
    }
}

/// An entry as `show` and every write print it: the row's keys, then `thread` and `check`.
#[derive(Debug, Serialize)]
pub struct Shown {
    #[serde(flatten)]
    row: Row,
    thread: Vec<Reply>,
    check: Option<()>,
}

impl From<BoardDetail> for Shown {
    fn from(detail: BoardDetail) -> Self {
        Shown {
            row: detail.entry.into(),
            thread: detail.thread.into_iter().map(Reply::from).collect(),
            check: None,
        }
    }
}

impl Render for Shown {
    fn markdown(&self) -> String {
        let row = &self.row;
        let mut text = format!("# {} · {}\n\n{}", row.key, row.summary, row.fields());
        text.push_str("\n## Thread\n\n");
        if self.thread.is_empty() {
            text.push_str("None.\n");
        }
        for reply in &self.thread {
            text.push_str(&format!(
                "- {} · {} · {} ({})\n",
                reply.at,
                reply.author.text(),
                reply.kind,
                reply.side
            ));
            for line in reply.body.trim_end().lines() {
                if line.is_empty() {
                    text.push('\n');
                } else {
                    text.push_str(&format!("  {line}\n"));
                }
            }
        }
        text
    }
}

//! A request as `nxs request list` and `show` print it (RFC 0009, "Public surfaces this RFC
//! brings", JSON output). A row of `list` holds `id`, `key`, `title`, `from` and `to` (each a
//! repository as `nxs repository list` prints it), `direction`, `status`, `conflict`, `goal`,
//! `opened_by`, `opened_at`, `status_at` and `comments`; `show` adds `body`, `thread` and
//! `tickets`, `null` when no repository space is held.

use nexus_flow_facade::{Request, RequestDetail, RequestGoal, RequestTicket, ThreadEntry};
use serde::Serialize;

use crate::cmd::repository::Row as RepositoryRow;
use crate::output::{Render, Style};

mod pretty;

/// The goal a request serves.
#[derive(Debug, Serialize)]
pub struct Goal {
    id: String,
    title: String,
    in_focus: bool,
}

impl From<RequestGoal> for Goal {
    fn from(goal: RequestGoal) -> Self {
        Goal {
            id: goal.id,
            title: goal.title,
            in_focus: goal.in_focus,
        }
    }
}

/// One request, with its keys in the order RFC 0009 lists them.
#[derive(Debug, Serialize)]
pub struct Row {
    id: String,
    key: String,
    title: String,
    from: RepositoryRow,
    to: RepositoryRow,
    direction: &'static str,
    status: &'static str,
    conflict: Option<bool>,
    goal: Option<Goal>,
    opened_by: String,
    opened_at: String,
    status_at: String,
    comments: u32,
}

impl From<Request> for Row {
    fn from(request: Request) -> Self {
        Row {
            id: request.id,
            key: request.key,
            title: request.title,
            from: request.from.into(),
            to: request.to.into(),
            direction: request.direction.as_str(),
            status: request.status.as_str(),
            conflict: request.conflict,
            goal: request.goal.map(Goal::from),
            opened_by: request.opened_by,
            opened_at: request.opened_at,
            status_at: request.status_at,
            comments: request.comments,
        }
    }
}

impl Row {
    /// The request in one line: its key, title, status, and the repositories it goes between.
    pub(crate) fn line(&self) -> String {
        format!(
            "{} · {} · {} · {} → {}",
            self.key, self.title, self.status, self.from.name, self.to.name
        )
    }
}

/// One thread entry.
#[derive(Debug, Serialize)]
pub struct Entry {
    id: String,
    kind: String,
    status: Option<&'static str>,
    body: String,
    author: String,
    at: String,
}

impl From<ThreadEntry> for Entry {
    fn from(entry: ThreadEntry) -> Self {
        Entry {
            id: entry.id,
            kind: entry.kind,
            status: entry.status.map(|s| s.as_str()),
            body: entry.body,
            author: entry.author,
            at: entry.at,
        }
    }
}

/// One of the repository's tickets for the request.
#[derive(Debug, Serialize)]
pub struct Ticket {
    id: String,
    title: String,
    relation: String,
    done: Option<bool>,
    on_main: Option<bool>,
}

impl From<RequestTicket> for Ticket {
    fn from(ticket: RequestTicket) -> Self {
        Ticket {
            id: ticket.id,
            title: ticket.title,
            relation: ticket.relation,
            done: ticket.done,
            on_main: ticket.on_main,
        }
    }
}

/// A request as `show` prints it: the row's keys, then `body`, `thread` and `tickets`.
#[derive(Debug, Serialize)]
pub struct Shown {
    #[serde(flatten)]
    row: Row,
    body: String,
    thread: Vec<Entry>,
    tickets: Option<Vec<Ticket>>,
}

impl From<RequestDetail> for Shown {
    fn from(detail: RequestDetail) -> Self {
        Shown {
            row: detail.request.into(),
            body: detail.body,
            thread: detail.thread.into_iter().map(Entry::from).collect(),
            tickets: detail
                .tickets
                .map(|tickets| tickets.into_iter().map(Ticket::from).collect()),
        }
    }
}

impl Render for Shown {
    fn markdown(&self) -> String {
        let row = &self.row;
        let mut text = format!("# {} · {}\n\n", row.key, row.title);
        text.push_str(&format!("- Status: {}\n", row.status));
        text.push_str(&format!("- From: {}\n", row.from.name));
        text.push_str(&format!("- To: {}\n", row.to.name));
        text.push_str(&format!("- Direction: {}\n", row.direction));
        if let Some(goal) = &row.goal {
            let focus = if goal.in_focus { ", in focus" } else { "" };
            text.push_str(&format!("- Goal: {}{focus}\n", goal.title));
        }
        text.push_str(&format!(
            "- Opened: {} by {}\n",
            row.opened_at, row.opened_by
        ));
        text.push_str(&format!("- Status set: {}\n", row.status_at));
        text.push_str(&format!("- Comments: {}\n", row.comments));
        text.push_str(&format!("- Id: {}\n", row.id));
        if !self.body.trim().is_empty() {
            text.push_str(&format!("\n{}\n", self.body.trim_end()));
        }
        text.push_str("\n## Thread\n\n");
        if self.thread.is_empty() {
            text.push_str("None.\n");
        }
        for entry in &self.thread {
            let what = match entry.status {
                Some(status) => format!("{}: {status}", entry.kind),
                None => entry.kind.clone(),
            };
            text.push_str(&format!("- {} · {} · {what}\n", entry.at, entry.author));
            if !entry.body.trim().is_empty() {
                text.push('\n');
                for line in entry.body.trim_end().lines() {
                    if line.is_empty() {
                        text.push('\n');
                    } else {
                        text.push_str(&format!("  {line}\n"));
                    }
                }
            }
        }
        text.push_str("\n## Tickets\n\n");
        match &self.tickets {
            None => text.push_str("Not known: this database holds no repository space.\n"),
            Some(tickets) if tickets.is_empty() => text.push_str("None.\n"),
            Some(tickets) => {
                for ticket in tickets {
                    text.push_str(&format!(
                        "- `{}` · {} · {} · done: {} · on main: {}\n",
                        ticket.id,
                        ticket.title,
                        ticket.relation,
                        known(ticket.done),
                        known(ticket.on_main)
                    ));
                }
            }
        }
        text
    }

    fn pretty(&self, style: &Style) -> String {
        pretty::shown(self, style)
    }
}

fn known(value: Option<bool>) -> String {
    value.map_or_else(|| "unknown".to_owned(), |v| v.to_string())
}

/// What `nxs request list` prints.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Listed(Vec<Row>);

impl From<Vec<Request>> for Listed {
    fn from(requests: Vec<Request>) -> Self {
        Listed(requests.into_iter().map(Row::from).collect())
    }
}

impl Render for Listed {
    fn markdown(&self) -> String {
        let mut text = String::from(
            "| key | title | direction | status | from | to | goal | opened |\n| --- | --- | --- | --- | --- | --- | --- | --- |\n",
        );
        for row in &self.0 {
            let goal = row.goal.as_ref().map_or("", |g| g.title.as_str());
            text.push_str(&format!(
                "| {} | {} | {} | {} | {} | {} | {} | {} |\n",
                row.key,
                cell(&row.title),
                row.direction,
                row.status,
                cell(&row.from.name),
                cell(&row.to.name),
                cell(goal),
                row.opened_at
            ));
        }
        text
    }

    fn pretty(&self, style: &Style) -> String {
        pretty::listed(self, style)
    }
}

/// `text` as a table cell: a `|` in it escaped.
fn cell(text: &str) -> String {
    text.replace('|', "\\|")
}

#[cfg(test)]
mod tests;

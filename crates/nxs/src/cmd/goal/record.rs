//! A goal as `nxs goal show` prints it (RFC 0005, "Public surfaces this RFC brings", JSON
//! output; RFC 0013, "Goals"): the keys of a goal in `nxs goal list`, `space`, `consumer`,
//! `contributors`, `moved_to` and `moved_from` among them, with `description` after the title, `tickets`
//! as a list instead of a number, each ticket with RFC 0002's `id`, `key`, `title`, `status`,
//! `ready`, `done` and `on_main`, and `requests`, each as `nxs request list` prints one. `nxs goal
//! add` prints the goal it added so: nothing serves it yet, so `tickets` is `[]`, or `null`
//! without a repository space, and `requests` is `[]`. Markdown names the tickets and the
//! requests under headings of their own for `show`.

use nexus_flow_facade::{Goal, GoalDetail, GoalMovedFrom, GoalMovedTo, GoalTicket};
use serde::Serialize;

use crate::cmd::pretty::fields;
use crate::cmd::request::record::Row as RequestRow;
use crate::output::{Render, Style};

/// One goal, with its keys in the order RFC 0005 lists them.
#[derive(Debug, Serialize)]
pub struct Record {
    id: String,
    key: String,
    title: String,
    /// `repository` or `coordination`, the space the goal lives in.
    space: &'static str,
    /// The repository a coordination goal serves; `null` for a repository goal and for a
    /// coordination goal that names none.
    consumer: Option<String>,
    /// The repositories that contribute to a coordination goal; `[]` for a repository goal.
    contributors: Vec<String>,
    /// The coordination goal a moved goal became.
    moved_to: Option<MovedTo>,
    /// The repository goal a coordination goal came from.
    moved_from: Option<MovedFrom>,
    description: Option<String>,
    reached_when: Option<String>,
    target_date: Option<String>,
    status: &'static str,
    position: Option<u32>,
    status_at: Option<String>,
    status_comment: Option<String>,
    status_by: Option<String>,
    owner: Option<String>,
    created_at: Option<String>,
    created_by: Option<String>,
    conflict: Option<bool>,
    tickets: Option<Vec<Ticket>>,
    requests: Vec<RequestRow>,
    /// The verb that wrote the goal; only the pretty view names it.
    #[serde(skip)]
    verb: Verb,
}

/// The coordination goal a moved goal became: its object id, and its key and title, `null` both
/// where this database does not hold the coordination space.
#[derive(Debug, Serialize)]
pub struct MovedTo {
    id: String,
    key: Option<String>,
    title: Option<String>,
}

impl From<GoalMovedTo> for MovedTo {
    fn from(to: GoalMovedTo) -> Self {
        MovedTo {
            id: to.id,
            key: to.key,
            title: to.title,
        }
    }
}

impl MovedTo {
    fn line(&self) -> String {
        match (&self.key, &self.title) {
            (Some(key), Some(title)) => format!("{key} · {title}"),
            _ => self.id.clone(),
        }
    }
}

/// The repository goal a coordination goal came from: the repository's name in the coordination,
/// the goal's key where this database holds that repository space, and its object id.
#[derive(Debug, Serialize)]
pub struct MovedFrom {
    repository: Option<String>,
    key: Option<String>,
    id: String,
}

impl From<GoalMovedFrom> for MovedFrom {
    fn from(from: GoalMovedFrom) -> Self {
        MovedFrom {
            repository: from.repository,
            key: from.key,
            id: from.id,
        }
    }
}

impl MovedFrom {
    fn line(&self) -> String {
        let goal = self.key.clone().unwrap_or_else(|| self.id.clone());
        match &self.repository {
            Some(repository) => format!("{repository} {goal}"),
            None => goal,
        }
    }
}

/// A ticket of this repository that serves the goal.
#[derive(Debug, Serialize)]
pub struct Ticket {
    id: String,
    key: String,
    title: String,
    status: String,
    ready: Option<bool>,
    done: Option<bool>,
    on_main: Option<bool>,
}

impl From<GoalTicket> for Ticket {
    fn from(ticket: GoalTicket) -> Self {
        Ticket {
            id: ticket.id,
            key: ticket.key,
            title: ticket.title,
            status: ticket.status,
            ready: ticket.ready,
            done: ticket.done,
            on_main: ticket.on_main,
        }
    }
}

impl Ticket {
    /// The ticket in one line: its key, title, status and what of `ready`, `done` and `on_main`
    /// holds.
    fn line(&self) -> String {
        let mut state = vec![self.status.clone()];
        let flags = [
            (self.ready, "ready"),
            (self.done, "done"),
            (self.on_main, "on main"),
        ];
        state.extend(
            flags
                .into_iter()
                .filter(|(value, _)| *value == Some(true))
                .map(|(_, name)| name.to_owned()),
        );
        format!("{} · {} · {}", self.key, self.title, state.join(", "))
    }
}

/// The verb that wrote a goal, or `Show` for one that is only read.
#[derive(Debug, Clone, Copy)]
pub enum Verb {
    Add,
    Status,
    Edit,
    Move,
    Contributor,
    Show,
}

impl Record {
    /// The goal, as `verb` wrote it.
    pub fn by(self, verb: Verb) -> Self {
        Record { verb, ..self }
    }
}

impl From<Goal> for Record {
    fn from(goal: Goal) -> Self {
        Record {
            id: goal.id,
            key: goal.key,
            title: goal.title,
            space: goal.space.as_str(),
            consumer: goal.consumer,
            contributors: goal.contributors,
            moved_to: goal.moved_to.map(MovedTo::from),
            moved_from: goal.moved_from.map(MovedFrom::from),
            description: goal.description,
            reached_when: goal.reached_when,
            target_date: goal.target_date,
            status: goal.status.as_str(),
            position: goal.position,
            status_at: goal.status_at,
            status_comment: goal.status_comment,
            status_by: goal.status_by,
            owner: goal.owner,
            created_at: goal.created_at,
            created_by: goal.created_by,
            conflict: goal.conflict,
            tickets: goal.tickets.map(|_| Vec::new()),
            requests: Vec::new(),
            verb: Verb::Add,
        }
    }
}

impl From<GoalDetail> for Record {
    fn from(detail: GoalDetail) -> Self {
        Record {
            tickets: detail
                .tickets
                .map(|tickets| tickets.into_iter().map(Ticket::from).collect()),
            requests: detail.requests.into_iter().map(RequestRow::from).collect(),
            verb: Verb::Show,
            ..Record::from(detail.goal)
        }
    }
}

impl Record {
    /// The contributors in one line, `None` for none.
    fn contributor_line(&self) -> Option<String> {
        (!self.contributors.is_empty()).then(|| self.contributors.join(", "))
    }

    /// The tickets and the requests under headings of their own, as `show` adds them.
    fn served(&self, line: impl Fn(&str) -> String) -> String {
        let tickets = match &self.tickets {
            None => "Not known: this database holds no repository space.\n".to_owned(),
            Some(tickets) if tickets.is_empty() => "None.\n".to_owned(),
            Some(tickets) => tickets.iter().map(|t| line(&t.line())).collect(),
        };
        let requests: String = if self.requests.is_empty() {
            "None.\n".to_owned()
        } else {
            self.requests.iter().map(|r| line(&r.line())).collect()
        };
        format!("\n## Tickets\n\n{tickets}\n## Requests\n\n{requests}")
    }
}

impl Render for Record {
    fn markdown(&self) -> String {
        let mut text = format!("# {} · {}\n\n", self.key, self.title);
        let status = match self.position {
            Some(position) => format!("{}, position {position}", self.status),
            None => self.status.to_owned(),
        };
        text.push_str(&format!("- Status: {status}\n"));
        text.push_str(&format!("- Space: {}\n", self.space));
        let mut line = |name: &str, value: &Option<String>| {
            if let Some(value) = value {
                text.push_str(&format!("- {name}: {value}\n"));
            }
        };
        line("Consumer", &self.consumer);
        line("Contributors", &self.contributor_line());
        line("Moved to", &self.moved_to.as_ref().map(MovedTo::line));
        line("Moved from", &self.moved_from.as_ref().map(MovedFrom::line));
        line("Reached when", &self.reached_when);
        line("Target date", &self.target_date);
        line("Owner", &self.owner);
        line("Status set", &self.status_at);
        line("Status set by", &self.status_by);
        line("Status comment", &self.status_comment);
        line("Created", &self.created_at);
        line("Created by", &self.created_by);
        line("Id", &Some(self.id.clone()));
        if let Some(description) = &self.description {
            text.push_str(&format!("\n{}\n", description.trim_end()));
        }
        if let Verb::Show = self.verb {
            text.push_str(&self.served(|t| format!("- {t}\n")));
        }
        text
    }

    /// One `✓` line naming the write, `add`'s naming the space it wrote to, the goal's fields
    /// aligned, and its description; the id, the times and who set what only with `-v`.
    fn pretty(&self, style: &Style) -> String {
        let key = &self.key;
        let first = match self.verb {
            Verb::Add => format!("✓ added goal {key} to the {} space", self.space),
            Verb::Status => format!("✓ set goal {key} to {}", self.status),
            Verb::Edit => format!("✓ edited goal {key}"),
            Verb::Move => match &self.moved_from {
                Some(from) => format!(
                    "✓ moved goal {} to the coordination space as {key}",
                    from.key.as_deref().unwrap_or(&from.id)
                ),
                None => format!("✓ moved goal to the coordination space as {key}"),
            },
            Verb::Contributor => format!("✓ added a contributor to goal {key}"),
            Verb::Show => format!("goal {key}"),
        };
        let status = match self.position {
            Some(position) => format!("{}, position {position}", self.status),
            None => self.status.to_owned(),
        };
        let mut shown: Vec<(&str, String)> = Vec::new();
        if style.verbose {
            shown.push(("id", self.id.clone()));
        }
        shown.push(("title", self.title.clone()));
        shown.push(("status", status));
        shown.push(("space", self.space.to_owned()));
        let mut some = |name, value: &Option<String>| {
            if let Some(value) = value {
                shown.push((name, value.clone()));
            }
        };
        some("consumer", &self.consumer);
        some("contributors", &self.contributor_line());
        some("moved to", &self.moved_to.as_ref().map(MovedTo::line));
        some("moved from", &self.moved_from.as_ref().map(MovedFrom::line));
        some("reached when", &self.reached_when);
        some("target date", &self.target_date);
        some("owner", &self.owner);
        if style.verbose {
            some("created", &self.created_at);
            some("created by", &self.created_by);
            some("status set", &self.status_at);
            some("status by", &self.status_by);
            some("status comment", &self.status_comment);
        }
        let first = match self.verb {
            Verb::Show => first,
            _ => style.ok(&first),
        };
        let mut text = format!("{first}\n\n{}", fields(style, &shown));
        if let Some(description) = &self.description {
            text.push_str(&format!("\n{}\n", description.trim_end()));
        }
        if let Verb::Show = self.verb {
            text.push_str(&self.served(|t| format!("  {t}\n")));
        }
        text
    }
}

#[cfg(test)]
mod tests;

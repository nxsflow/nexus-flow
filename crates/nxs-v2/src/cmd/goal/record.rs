//! A goal as `nxs goal show` prints it (RFC 0005, "Public surfaces this RFC brings", JSON
//! output): the keys of a goal in `nxs goal list`, with `description` after the title, `tickets`
//! as a list instead of a number, and `requests`. `nxs goal add` prints the goal it added so:
//! no ticket serves it yet, so `tickets` is `[]`, or `null` without a repository space, and
//! `requests` is `[]` until requests exist (RFC 0009).

use nexus_flow_seam::Goal;
use serde::Serialize;

use crate::output::Render;

/// One goal, with its keys in the order RFC 0005 lists them.
#[derive(Debug, Serialize)]
pub struct Record {
    id: String,
    key: String,
    title: String,
    description: Option<String>,
    reached_when: Option<String>,
    status: &'static str,
    position: Option<u32>,
    status_at: Option<String>,
    status_comment: Option<String>,
    status_by: Option<String>,
    owner: Option<String>,
    created_at: Option<String>,
    created_by: Option<String>,
    conflict: Option<bool>,
    tickets: Option<Vec<serde_json::Value>>,
    requests: Vec<serde_json::Value>,
    /// The verb that wrote the goal; only the pretty view names it.
    #[serde(skip)]
    verb: Verb,
}

/// The verb that wrote a goal.
#[derive(Debug, Clone, Copy)]
pub enum Verb {
    Add,
    Status,
    Edit,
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
            description: goal.description,
            reached_when: goal.reached_when,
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

impl Render for Record {
    fn markdown(&self) -> String {
        let mut text = format!("# {} · {}\n\n", self.key, self.title);
        let status = match self.position {
            Some(position) => format!("{}, position {position}", self.status),
            None => self.status.to_owned(),
        };
        text.push_str(&format!("- Status: {status}\n"));
        let mut line = |name: &str, value: &Option<String>| {
            if let Some(value) = value {
                text.push_str(&format!("- {name}: {value}\n"));
            }
        };
        line("Reached when", &self.reached_when);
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
        text
    }
}

#[cfg(test)]
mod tests;

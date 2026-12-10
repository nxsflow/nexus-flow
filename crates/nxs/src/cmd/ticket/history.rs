//! `nxs ticket history <key>` (RFC 0002, "Commands, JSON and the seam"; RFC 0008, "The migration
//! records"), through the seam's `Engine::ticket_history`, as the member it runs as (NXS-370).
//! JSON prints a record, `{key, id, v1_id, v1, waits_for}`. `v1` lists a moved ticket's v1 ops
//! oldest first, each `{position, origin, kind, author, wall_clock, lamport, site, outcome}` as
//! its migration record holds it, and is `null` for a ticket made in v2, which has no v1 part.
//! `site` is a string, since v1's site is a 19-digit number that a JavaScript reader cannot hold
//! exactly (decided by the owner, NXS-304). `waits_for` names what the changes made in v2 wait
//! for, R6. Each op carries `value`, the value it wrote as v1's `--json` gave the field (a
//! string, or a list entry as `{label, value}`), or `null` when it wrote none (NXS-366). `--md`
//! prints a title line, a line per v1 op with its time, author, op and field (`set title`) and the
//! value as JSON, and a line on the wait. In a terminal it prints a screen of its own (`screen`,
//! NXS-367).

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, History, Options, V1Change, V1Value};
use serde::Serialize;

use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style, Zone};

mod screen;

/// The arguments of `nxs ticket history`.
#[derive(Debug, Args)]
pub struct HistoryArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
}

/// A ticket's history, as `nxs ticket history` prints it.
#[derive(Debug, Serialize)]
pub struct HistoryRecord {
    key: String,
    id: String,
    v1_id: Option<String>,
    v1: Option<Vec<ChangeRow>>,
    waits_for: &'static str,
}

/// One v1 op of a moved ticket's history.
#[derive(Debug, Clone, Serialize)]
struct ChangeRow {
    position: i64,
    origin: String,
    kind: String,
    author: Option<String>,
    wall_clock: Option<String>,
    lamport: i64,
    /// v1's site, as a string: it is wider than a JavaScript number holds exactly.
    site: String,
    outcome: String,
    /// The value the op wrote, as v1's `--json` gives the field; `None` when it wrote none.
    value: Option<ValueRow>,
}

/// The value a v1 op wrote, as v1's `--json` gave the field: a string, or a list field's entry
/// as `{label, value}`, with `label` only when it is set.
#[derive(Debug, Clone, Serialize)]
#[serde(untagged)]
enum ValueRow {
    Text(String),
    Entry {
        #[serde(skip_serializing_if = "Option::is_none")]
        label: Option<String>,
        value: String,
    },
}

impl From<V1Value> for ValueRow {
    fn from(value: V1Value) -> Self {
        match value {
            V1Value::Text(text) => ValueRow::Text(text),
            V1Value::Entry { value, label } => ValueRow::Entry { label, value },
        }
    }
}

impl From<V1Change> for ChangeRow {
    fn from(c: V1Change) -> Self {
        ChangeRow {
            position: c.position,
            origin: c.origin,
            kind: c.kind,
            author: c.author,
            wall_clock: c.wall_clock,
            lamport: c.lamport,
            site: c.site.to_string(),
            outcome: c.outcome,
            value: c.value.map(ValueRow::from),
        }
    }
}

impl From<History> for HistoryRecord {
    fn from(h: History) -> Self {
        HistoryRecord {
            key: h.key,
            id: h.id,
            v1_id: h.v1_id,
            v1: h
                .v1
                .map(|changes| changes.into_iter().map(ChangeRow::from).collect()),
            waits_for: h.waits_for,
        }
    }
}

impl Render for HistoryRecord {
    fn markdown(&self) -> String {
        let mut md = format!("# {} history\n\n", self.key);
        match (&self.v1_id, &self.v1) {
            (Some(v1_id), Some(changes)) => {
                md.push_str(&format!("Moved from v1 as `{v1_id}`.\n\n"));
                for c in changes {
                    let value = c.value.as_ref().map_or_else(String::new, |v| {
                        format!(": {}", serde_json::to_string(v).unwrap_or_default())
                    });
                    md.push_str(&format!(
                        "- {} {}: {}{value} ({})\n",
                        c.wall_clock.as_deref().unwrap_or("-"),
                        c.author.as_deref().unwrap_or("-"),
                        md_change(&c.kind),
                        c.outcome
                    ));
                }
                if !changes.is_empty() {
                    md.push('\n');
                }
            }
            _ => md.push_str("Made in v2: no history from v1.\n\n"),
        }
        md.push_str(&format!(
            "The changes made in v2 wait for {} (who signed a change).\n",
            self.waits_for
        ));
        md
    }

    fn pretty(&self, style: &Style) -> String {
        screen::screen(self, style, Zone::Local)
    }
}

/// The op and field of the v1 op `kind` as `--md` names them: `set title` for
/// `task/item/set/title`, the field qualified by its target when that is not the ticket item
/// (`set note.deleted`), the op alone when there is no field (`create`); a kind of another shape as
/// it is.
fn md_change(kind: &str) -> String {
    let parts: Vec<&str> = kind.split('/').collect();
    let [_, target, op, field] = parts[..] else {
        return kind.to_owned();
    };
    match (target, field) {
        ("item", "") => op.to_owned(),
        ("item", field) => format!("{op} {field}"),
        (target, "") => format!("{op} {target}"),
        (target, field) => format!("{op} {target}.{field}"),
    }
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: HistoryArgs,
) -> Result<HistoryRecord, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    Ok(block_on(engine.ticket_history(&args.key))?.into())
}

#[cfg(test)]
mod tests;

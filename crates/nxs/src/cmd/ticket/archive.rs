//! `nxs ticket archive <key>...` and `nxs ticket unarchive <key>...` (RFC 0002, "Statuses,
//! closing and reopening"), through `Engine::ticket_archive` and `Engine::ticket_unarchive`, with
//! v1's cascades: archiving hides a closed epic with its subtree only when all of it is closed,
//! unarchiving shows a ticket with the archived tickets above it. Each prints v1's batch result,
//! `{"<verb>": [keys], "results": [{id, status, reason}]}`, and exits 0 when the batch ran, a
//! refused root included, as v1's `nxf archive` does. In a terminal it counts the tickets in
//! one `✓` line.

use std::path::Path;

use clap::Args;
use nexus_flow_facade::{BatchResult, DataDirError, Options};
use serde::ser::{SerializeMap, SerializeStruct};
use serde::{Serialize, Serializer};

use super::record::line;
use crate::block_on::block_on;
use crate::error::CliError;
use crate::output::{Render, Style};

/// The arguments of `nxs ticket archive` and `nxs ticket unarchive`.
#[derive(Debug, Args)]
pub struct ArchiveArgs {
    /// The tickets' keys, such as ka.42, or their object ids; each is a root of the cascade.
    #[arg(required = true, value_name = "key")]
    keys: Vec<String>,
}

/// A batch's result as v1 prints it, under the verb's own word.
pub struct Printed {
    verb: &'static str,
    result: BatchResult,
}

pub fn archive(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ArchiveArgs,
) -> Result<Printed, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let result = block_on(engine.ticket_archive(&args.keys))?;
    Ok(Printed {
        verb: "archived",
        result,
    })
}

pub fn unarchive(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: ArchiveArgs,
) -> Result<Printed, CliError> {
    let engine = crate::run_as::engine(dir, options)?;
    let result = block_on(engine.ticket_unarchive(&args.keys))?;
    Ok(Printed {
        verb: "unarchived",
        result,
    })
}

/// One root's outcome, as v1 prints it: `status` the verb, or `failed` with a `reason`.
struct Outcome<'a> {
    id: &'a str,
    status: &'static str,
    reason: Option<&'static str>,
}

impl Serialize for Outcome<'_> {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut outcome = serializer.serialize_struct("Outcome", 3)?;
        outcome.serialize_field("id", self.id)?;
        outcome.serialize_field("status", self.status)?;
        outcome.serialize_field("reason", &self.reason)?;
        outcome.end()
    }
}

impl Printed {
    fn outcomes(&self) -> impl Iterator<Item = Outcome<'_>> {
        self.result.outcomes.iter().map(|o| Outcome {
            id: &o.id,
            status: if o.ok { self.verb } else { "failed" },
            reason: o.reason.map(|r| r.code()),
        })
    }
}

impl Serialize for Printed {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let results: Vec<Outcome<'_>> = self.outcomes().collect();
        let mut map = serializer.serialize_map(Some(2))?;
        map.serialize_entry(self.verb, &self.result.affected)?;
        map.serialize_entry("results", &results)?;
        map.end()
    }
}

impl Render for Printed {
    /// `✓ Archived <n> tickets`, or `nothing archived`, then each refused root dimmed.
    fn pretty(&self, style: &Style) -> String {
        let n = self.result.affected.len();
        let mut text = match n {
            0 => format!("{}\n", style.dim(&format!("nothing {}", self.verb))),
            1 => line(style, &format!("{} 1 ticket", capitalized(self.verb))),
            n => line(style, &format!("{} {n} tickets", capitalized(self.verb))),
        };
        for outcome in self.outcomes().filter(|o| o.reason.is_some()) {
            let reason = outcome.reason.unwrap_or("failed");
            let refused = format!("not {} {}: {reason}", self.verb, outcome.id);
            text.push_str(&format!("  {}\n", style.dim(&refused)));
        }
        text
    }

    /// v1's lines: what the batch changed, or `nothing <verb>`, then each refused root.
    fn markdown(&self) -> String {
        let affected = &self.result.affected;
        let mut text = if affected.is_empty() {
            format!("nothing {}\n", self.verb)
        } else {
            let count = match affected.len() {
                1 => "1 item".to_owned(),
                n => format!("{n} items"),
            };
            format!("{} {} ({count})\n", self.verb, affected.join(", "))
        };
        for outcome in self.outcomes().filter(|o| o.reason.is_some()) {
            let reason = outcome.reason.unwrap_or("failed");
            text.push_str(&format!("failed {}: {reason}\n", outcome.id));
        }
        text
    }
}

/// `verb` with its first letter a capital.
fn capitalized(verb: &str) -> String {
    let mut chars = verb.chars();
    chars
        .next()
        .map_or_else(String::new, |c| c.to_uppercase().chain(chars).collect())
}

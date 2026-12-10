//! `nxs ticket update <key>` (RFC 0002, "Commands, JSON and the seam"), through the seam's
//! `Engine::ticket_update`: `--set <field>=<value>` and the relation flags change the ticket's
//! fields, edges and labels in one change, and it prints the ticket as `nxs ticket show` prints
//! it, in a terminal one line ([`Done`]). The checks are the store's, so `--set` refuses a field `nxs` writes itself, such as `key`,
//! `createdBy` or `v1Id`, with the same message wherever it comes from.
//!
//! A lone `-` reads the fields to set from stdin instead of `--set`, as one JSON object whose
//! keys are the fields `--set` names, as v1's `update -` reads it: a text is the value, `null`
//! clears the field, and a number or boolean is its JSON text, such as the priority `3`. The
//! relation flags may stand beside it; `--set` may not, so a field never comes from two sources.

use std::io::Read;
use std::path::Path;

use clap::Args;
use nexus_flow_facade::{DataDirError, Options, TicketUpdate};

use super::read_stdin;
use super::record::{Done, Verb};
use crate::block_on::block_on;
use crate::error::{CliError, Kind};

/// The arguments of `nxs ticket update`.
#[derive(Debug, Args)]
pub struct UpdateArgs {
    /// The ticket's key, such as ka.42, or its object id.
    key: String,
    /// A field and its value, such as title=New; an empty value clears an optional field;
    /// repeatable.
    #[arg(long = "set", value_name = "field=value")]
    set: Vec<String>,
    /// A ticket it comes to depend on; repeatable.
    #[arg(long = "add-dep", value_name = "key")]
    add_dep: Vec<String>,
    /// A ticket it no longer depends on; repeatable.
    #[arg(long = "remove-dep", value_name = "key")]
    remove_dep: Vec<String>,
    /// A ticket it comes to contribute to, without blocking it; repeatable.
    #[arg(long = "add-contributes", value_name = "key")]
    add_contributes: Vec<String>,
    /// A ticket it no longer contributes to; repeatable.
    #[arg(long = "remove-contributes", value_name = "key")]
    remove_contributes: Vec<String>,
    /// A ticket it comes to mention; repeatable.
    #[arg(long = "add-mention", value_name = "key")]
    add_mention: Vec<String>,
    /// A ticket it no longer mentions; repeatable.
    #[arg(long = "remove-mention", value_name = "key")]
    remove_mention: Vec<String>,
    /// A label to add; repeatable.
    #[arg(long = "add-label", value_name = "label")]
    add_label: Vec<String>,
    /// A label to remove; repeatable.
    #[arg(long = "remove-label", value_name = "label")]
    remove_label: Vec<String>,
    /// `-` reads the fields to set as one JSON object from stdin.
    #[arg(value_name = "-")]
    payload: Option<String>,
}

pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: UpdateArgs,
    stdin: &mut dyn Read,
) -> Result<Done, CliError> {
    let set = match args.payload.as_deref() {
        Some("-") if !args.set.is_empty() => {
            return Err(validation(
                "- reads the fields to set from stdin, so it takes no --set beside it".to_owned(),
            ))
        }
        Some("-") => from_payload(stdin)?,
        Some(other) => {
            return Err(validation(format!(
                "{other:?} is no argument of nxs ticket update; only - reads the fields from stdin"
            )))
        }
        None => args
            .set
            .iter()
            .map(|pair| assignment(pair))
            .collect::<Result<_, _>>()?,
    };
    let update = TicketUpdate {
        set,
        add_dep: args.add_dep,
        remove_dep: args.remove_dep,
        add_contributes: args.add_contributes,
        remove_contributes: args.remove_contributes,
        add_mention: args.add_mention,
        remove_mention: args.remove_mention,
        add_label: args.add_label,
        remove_label: args.remove_label,
    };
    let engine = crate::run_as::engine(dir, options)?;
    let ticket = block_on(engine.ticket_update(&args.key, update))?;
    Ok(Done {
        verb: Verb::Updated,
        record: ticket.into(),
    })
}

/// `field=value`, split at the first `=`.
fn assignment(pair: &str) -> Result<(String, String), CliError> {
    match pair.split_once('=') {
        Some((field, value)) => Ok((field.to_owned(), value.to_owned())),
        None => Err(validation(format!(
            "--set {pair:?} names no value; write it as <field>=<value>, with an empty value to clear the field"
        ))),
    }
}

/// The fields to set from the JSON object on stdin, by name.
fn from_payload(stdin: &mut dyn Read) -> Result<Vec<(String, String)>, CliError> {
    let text = read_stdin(stdin)?;
    let object: serde_json::Map<String, serde_json::Value> = serde_json::from_str(&text)
        .map_err(|e| validation(format!("the fields on stdin are no JSON object: {e}")))?;
    Ok(object
        .into_iter()
        .map(|(field, value)| {
            let value = match value {
                serde_json::Value::Null => String::new(),
                serde_json::Value::String(text) => text,
                other => other.to_string(),
            };
            (field, value)
        })
        .collect())
}

fn validation(msg: String) -> CliError {
    CliError {
        kind: Kind::Validation,
        msg,
    }
}

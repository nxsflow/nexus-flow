//! `nxs migrate --from-linear <snapshot> --tag <tag> [--check]` (NXS-427): imports this
//! repository's tickets from a Linear snapshot into its space, or with `--check` reports what the
//! import would write and writes nothing. It runs as the device's member, through
//! `Engine::migrate_linear` and `Engine::migrate_linear_check`, and prints their report: JSON by
//! default, Markdown with `--md`. The snapshot is written by `cargo xtask linear-export`; the
//! import reads only the file.

use std::path::{Path, PathBuf};

use nexus_flow_facade::{
    DataDirError, Engine, Error, InitError, LinearImportEntry, LinearImportError,
    LinearImportOptions, LinearImportReport, Options, RootError,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::count;
use crate::error::{CliError, Kind};
use crate::output::{Format, Render};
use crate::Outcome;

/// What the import prints: the report, as the seam returns it.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Printed(LinearImportReport);

/// Runs the import, or its dry run with `check`, in `dir`, and prints its report in `format`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    snapshot: PathBuf,
    tag: String,
    check: bool,
    format: Format,
) -> Outcome {
    match report(dir, options, snapshot, tag, check) {
        Ok(printed) => Outcome {
            stdout: format.render(&printed).into_bytes(),
            stderr: Vec::new(),
            code: 0,
        },
        Err(e) => e.outcome(format),
    }
}

fn report(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    snapshot: PathBuf,
    tag: String,
    check: bool,
) -> Result<Printed, CliError> {
    let options = options()?;
    let engine = block_on(Engine::open_with(dir, options)).map_err(no_space)?;
    let import = LinearImportOptions {
        snapshot: dir.join(snapshot),
        tag,
    };
    let report = if check {
        block_on(engine.migrate_linear_check(import))
    } else {
        block_on(engine.migrate_linear(import))
    }
    .map_err(refused)?;
    Ok(Printed(report))
}

/// A folder outside any repository is `no_space`, as for the move.
fn no_space(e: Error) -> CliError {
    match e {
        Error::Open(InitError::Root(RootError::NotFound { .. })) => CliError {
            kind: Kind::Migration("no_space"),
            msg: format!("no_space: {e}"),
        },
        e => e.into(),
    }
}

/// The import's refusal, with its code as the kind; a failure without one is `io`.
fn refused(e: LinearImportError) -> CliError {
    CliError {
        kind: e.code().map_or(Kind::Io, Kind::Migration),
        msg: e.to_string(),
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        let r = &self.0;
        let c = &r.counts;
        let state = serde_json::to_value(r.state)
            .ok()
            .and_then(|v| v.as_str().map(str::to_owned))
            .unwrap_or_default();
        let mut out = format!("# nxs migrate --from-linear: `{state}`\n\n");
        out.push_str(&format!(
            "- snapshot: workspace `{}`, team `{}`, exported {}, {}\n",
            r.snapshot.workspace,
            r.snapshot.team,
            r.snapshot.exported_at,
            count(r.snapshot.issues, "issue", "issues")
        ));
        out.push_str(&format!("- tag `{}`\n", r.tag));
        out.push_str(&format!(
            "- {} to create, {} present from an earlier import\n",
            count(c.create, "ticket", "tickets"),
            c.present
        ));
        out.push_str(&format!(
            "- edges: {} parent, {} depends on, {} mentions, {} replaced by\n",
            c.parent, c.depends_on, c.mentions, c.replaced_by
        ));
        out.push_str(&format!(
            "- {}; work links: {}\n",
            count(c.notes, "note", "notes"),
            listed(&c.work)
        ));
        for (name, map) in [
            ("types", &c.types),
            ("statuses", &c.statuses),
            ("Linear states", &c.linear_states),
            ("priorities", &c.priorities),
            ("labels", &c.labels),
        ] {
            out.push_str(&format!("- {name}: {}\n", listed(map)));
        }
        out.push_str("\n## Tickets\n\n");
        out.push_str("| Linear | Key | Type | Status | Priority | Parent | Title |\n");
        out.push_str("| --- | --- | --- | --- | --- | --- | --- |\n");
        for t in &r.tickets {
            let status = match &t.resolution {
                Some(resolution) => format!("{}/{resolution}", t.status),
                None => t.status.clone(),
            };
            out.push_str(&format!(
                "| `{}` | `{}` | {} | {} | {} | {} | {}{} |\n",
                t.identifier,
                t.key,
                t.kind,
                status,
                t.priority.map_or("unset".to_owned(), |p| format!("P{p}")),
                t.parent.as_deref().unwrap_or(""),
                t.title.replace('|', "\\|"),
                if t.present { " (present)" } else { "" }
            ));
        }
        out.push_str("\n## Reports\n\n");
        if r.reports.is_empty() {
            out.push_str("None.\n");
        }
        for entry in &r.reports {
            out.push_str(&format!("- {}\n", entry_line(entry)));
        }
        out.push_str("\n## Not carried\n\n");
        if r.not_carried.is_empty() {
            out.push_str("None.\n");
        }
        for n in &r.not_carried {
            out.push_str(&format!("- `{}` ({}): {}\n", n.what, n.count, n.detail));
        }
        out
    }
}

/// `name count` pairs, in name order, or `none`.
fn listed(map: &std::collections::BTreeMap<String, usize>) -> String {
    if map.is_empty() {
        return "none".to_owned();
    }
    map.iter()
        .map(|(name, count)| format!("{name} {count}"))
        .collect::<Vec<_>>()
        .join(", ")
}

/// One entry of `reports`: its kind, then each of its other keys with its value.
fn entry_line(entry: &LinearImportEntry) -> String {
    let value = serde_json::to_value(entry).unwrap_or_default();
    let kind = value["kind"].as_str().unwrap_or_default().to_owned();
    let fields: Vec<String> = value
        .as_object()
        .into_iter()
        .flatten()
        .filter(|(key, _)| key.as_str() != "kind")
        .map(|(key, v)| match v {
            serde_json::Value::String(s) => format!("{key} `{s}`"),
            other => format!("{key} `{other}`"),
        })
        .collect();
    format!("`{kind}`: {}", fields.join(", "))
}

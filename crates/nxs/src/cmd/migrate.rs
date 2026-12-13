//! `nxs migrate [--check] [--from <path>] [--undo]` (RFC 0008, "The command"): moves the v1
//! workspace of the repository it runs in, or the one `--from` names, into the repository space;
//! `--check` reads everything the move would read, writes nothing and prints the same report;
//! `--undo` rolls the move back on this replica. It runs as the device's member, through
//! `Engine::migrate`, `Engine::migrate_check` and `Engine::migrate_undo`, and prints their report:
//! JSON by default, Markdown with `--md` (RFC 0008, "What the move reports").
//!
//! A report that lists a note as `redacted_in_history` also prints a warning on stderr for it, in
//! every format: the text is hidden from every read, but stays in the change history of every
//! member and at the relay, so a secret it held must be rotated (RFC 0008, "Secrets and personal
//! data"; NXS-378). A `--check` before a catch-up lists the late redactions the catch-up would
//! write as `pending`, and warns that each will hide its note but leave its text in the change
//! history (NXS-419).
//!
//! A refusal with `verification_failed` prints the run's whole report beside the error object,
//! `{"error":{"kind","msg"},"report":{…}}`, with the refusal's exit code; with `--md` the
//! mismatches follow the error on stderr as a table (decided by the owner, NXS-394). The report of
//! `--undo` lists every deleted ticket that a member other than the migration member changed, as
//! `changed_after_move`.
//!
//! Outside a repository it refuses with RFC 0008's `no_space`, where other commands print
//! `no_workspace`.

use std::path::{Path, PathBuf};

use clap::Args;
use nexus_flow_facade::{
    DataDirError, Engine, Error, InitError, MigrateOptions, MigrationReport, MigrationReportEntry,
    Options, RootError,
};
use serde::Serialize;

use crate::block_on::block_on;
use crate::cmd::pretty::count;
use crate::error::{CliError, Kind};
use crate::output::{Format, Render};
use crate::Outcome;

/// What `nxs migrate --help` adds after the flags: the report's entries an undo and a refusal
/// add (RFC 0008, "What the move reports"; NXS-394).
pub const HELP: &str = "\
The report of --undo lists each deleted ticket that a member other than the migration member \
changed in v2, as {\"kind\": \"changed_after_move\", \"ticket\", \"v1\", \"members\"}: \
its work in v2 stays only in the deleted ticket.

A move or --check that refuses with verification_failed prints the run's whole report beside \
the error, {\"error\": {\"kind\", \"msg\"}, \"report\": {...}}, with exit code 1; the \
report's state is verification_failed and its mismatches list each difference as \
{kind, item, field, v1, v2}. With --md the mismatches follow the error on stderr as a table.";

/// The flags of `nxs migrate`.
#[derive(Debug, Args)]
pub struct MigrateArgs {
    /// Read everything the move would read, write nothing, and print the report.
    #[arg(long, conflicts_with = "undo")]
    check: bool,
    /// A v1 workspace (a `.nxs/` folder) other than the repository's own.
    #[arg(long, value_name = "path")]
    from: Option<PathBuf>,
    /// Roll the move back on this replica.
    #[arg(long)]
    undo: bool,
    /// Import this repository's tickets from a Linear snapshot instead of moving a v1 workspace.
    /// Write the snapshot first with `cargo xtask linear-export --team NXS --out <file>`, in a
    /// cloud session whose proxy adds the key for api.linear.app, or on a device with the key in
    /// LINEAR_API_KEY. The import reads only the file and never reaches Linear. Never commit the
    /// snapshot: it holds every ticket's text.
    #[arg(
        long,
        value_name = "snapshot",
        conflicts_with_all = ["from", "undo"],
        requires = "tag"
    )]
    from_linear: Option<PathBuf>,
    /// With --from-linear: the tag the imported tickets' keys are minted with, as
    /// `<tag>.<Linear number>`, such as `nx` for `nx.427`. It has no default; `--check` shows the
    /// keys.
    #[arg(long, value_name = "tag", requires = "from_linear")]
    tag: Option<String>,
}

/// What `nxs migrate` prints: the report, as the seam returns it.
#[derive(Debug, Serialize)]
#[serde(transparent)]
pub struct Printed(MigrationReport);

/// Runs `nxs migrate` in `dir` and prints its report in `format`, with a warning on stderr for
/// each note it lists as `redacted_in_history`.
pub fn run(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: MigrateArgs,
    format: Format,
) -> Outcome {
    if let (Some(snapshot), Some(tag)) = (args.from_linear.clone(), args.tag.clone()) {
        return super::migrate_linear::run(dir, options, snapshot, tag, args.check, format);
    }
    match report(dir, options, args) {
        Ok(printed) => Outcome {
            stdout: format.render(&printed).into_bytes(),
            stderr: printed
                .warnings()
                .iter()
                .map(|w| format.warning(w))
                .collect::<String>()
                .into_bytes(),
            code: 0,
        },
        Err(Refused { error, report }) => refusal(&error, report.as_deref(), format),
    }
}

/// A refusal of `nxs migrate`, with the run's report when it is `verification_failed`.
struct Refused {
    error: CliError,
    report: Option<Box<MigrationReport>>,
}

impl<E: Into<CliError>> From<E> for Refused {
    fn from(e: E) -> Self {
        Refused {
            error: e.into(),
            report: None,
        }
    }
}

/// What the process prints for the refusal `error`, with the run's report `report` beside it:
/// in JSON as `report` next to `error`, in Markdown and the pretty format as the table of its
/// mismatches after the error.
fn refusal(error: &CliError, report: Option<&MigrationReport>, format: Format) -> Outcome {
    let mut outcome = error.outcome(format);
    let Some(report) = report else {
        return outcome;
    };
    match format {
        Format::Json => {
            let object = serde_json::json!({ "kind": error.kind.as_str(), "msg": error.msg });
            outcome.stdout =
                format!("{{\"error\":{object},\"report\":{}}}\n", report.to_json()).into_bytes();
        }
        Format::Md | Format::Pretty(_) => {
            outcome
                .stderr
                .extend(format!("\n{}", mismatches(report)).into_bytes());
        }
    }
    outcome
}

/// The mismatches of `report` as a Markdown table, one row each.
fn mismatches(report: &MigrationReport) -> String {
    let mut out = "| kind | item | field | v1 | v2 |\n| --- | --- | --- | --- | --- |\n".to_owned();
    for m in &report.mismatches {
        out.push_str(&format!(
            "| `{}` | `{}` | `{}` | {} | {} |\n",
            cell(&m.kind),
            cell(&m.item),
            cell(&m.field),
            m.v1.as_deref()
                .map_or_else(|| "none".to_owned(), |v| format!("`{}`", cell(v))),
            m.v2.as_deref()
                .map_or_else(|| "none".to_owned(), |v| format!("`{}`", cell(v))),
        ));
    }
    out
}

/// A value fit for a table cell: its `|` escaped and its line breaks as `\n`.
fn cell(value: &str) -> String {
    value.replace('|', "\\|").replace('\n', "\\n")
}

/// Runs `nxs migrate` in `dir` and returns its report.
fn report(
    dir: &Path,
    options: impl FnOnce() -> Result<Options, DataDirError>,
    args: MigrateArgs,
) -> Result<Printed, Refused> {
    let options = options()?;
    let engine = block_on(Engine::open_with(dir, options)).map_err(no_space)?;
    let migrate = MigrateOptions {
        from: args.from.map(|from| dir.join(from)),
    };
    let report = if args.check {
        block_on(engine.migrate_check(migrate))
    } else if args.undo {
        block_on(engine.migrate_undo(migrate))
    } else {
        block_on(engine.migrate(migrate))
    };
    report.map(Printed).map_err(|e| {
        let report = match &e {
            Error::Migrate(e) => e.report().cloned().map(Box::new),
            _ => None,
        };
        Refused {
            error: e.into(),
            report,
        }
    })
}

impl Printed {
    /// The warnings of the report: one for each note it lists as `redacted_in_history`, pending
    /// or not.
    fn warnings(&self) -> Vec<String> {
        self.0
            .reports
            .iter()
            .filter_map(|r| match r {
                MigrationReportEntry::RedactedInHistory {
                    ticket,
                    note,
                    pending: false,
                } => Some(format!(
                    "the redacted note {note} of {ticket} is hidden from every read, but its text \
                     stays in the change history of every member and at the relay; rotate any \
                     secret it held"
                )),
                MigrationReportEntry::RedactedInHistory {
                    ticket,
                    note,
                    pending: true,
                } => Some(format!(
                    "the pending redaction of note {note} of {ticket} will hide it from every \
                     read, but its text stays in the change history of every member and at the \
                     relay; rotate any secret it held"
                )),
                _ => None,
            })
            .collect()
    }
}

/// A folder outside any repository is RFC 0008's `no_space`.
fn no_space(e: Error) -> CliError {
    match e {
        Error::Open(InitError::Root(RootError::NotFound { .. })) => CliError {
            kind: Kind::Migration("no_space"),
            msg: format!("no_space: {e}"),
        },
        e => e.into(),
    }
}

impl Render for Printed {
    fn markdown(&self) -> String {
        let r = &self.0;
        let c = &r.counts;
        let mut out = format!("# nxs migrate: `{}`\n\n", state(r));
        match &r.workspace {
            Some(w) => out.push_str(&format!(
                "- workspace `{}`: `{}`, replica `{}`, prefix `{}`, plugin `{}`, schema {}\n",
                w.path, w.id, w.replica, w.prefix, w.plugin, w.schema
            )),
            None => out.push_str("- no v1 workspace: the decision files only\n"),
        }
        out.push_str(&format!("- space `{}`\n", r.space));
        match (&r.run, &r.member, &r.tag) {
            (Some(run), member, tag) => out.push_str(&format!(
                "- run `{run}`, migration member `{}`, tag `{}`\n",
                member.as_deref().unwrap_or_default(),
                tag.as_deref().unwrap_or_default()
            )),
            (None, ..) => out.push_str("- no run: nothing is written\n"),
        }
        out.push_str(&format!(
            "- verified: {}\n",
            if r.verified { "yes" } else { "no" }
        ));
        out.push_str(&format!(
            "- {}: {} applied, {} with no effect, {} dropped, {} withheld; {} late, {}; {} skipped\n",
            count(c.ops, "op", "ops"),
            c.applied,
            c.no_effect,
            c.dropped,
            c.withheld,
            c.late,
            count(c.late_conflicts, "late conflict", "late conflicts"),
            count(c.chat_ops_skipped, "chat op", "chat ops")
        ));
        out.push_str(&format!(
            "- {}, {}, {}, {}\n",
            count(c.tickets, "ticket", "tickets"),
            count(c.notes, "note", "notes"),
            count(c.memories, "memory", "memories"),
            count(c.decision_files, "decision file", "decision files")
        ));
        out.push_str("\n## Reports\n\n");
        if r.reports.is_empty() {
            out.push_str("None.\n");
        }
        for report in &r.reports {
            out.push_str(&format!("- {}\n", entry(report)));
        }
        out.push_str("\n## Mismatches\n\n");
        if r.mismatches.is_empty() {
            out.push_str("None.\n");
        }
        for m in &r.mismatches {
            out.push_str(&format!(
                "- `{}` `{}` `{}`: v1 {}, v2 {}\n",
                m.kind,
                m.item,
                m.field,
                value(m.v1.as_deref()),
                value(m.v2.as_deref())
            ));
        }
        out
    }
}

/// The report's `state` as JSON prints it.
fn state(report: &MigrationReport) -> String {
    serde_json::to_value(report.state)
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .unwrap_or_default()
}

/// One entry of `reports`: its kind, then each of its own keys with its value, in order.
fn entry(report: &MigrationReportEntry) -> String {
    let fields: Vec<String> = report
        .fields()
        .iter()
        .map(|(key, value)| format!("{key} `{}`", plain(value)))
        .collect();
    format!("`{}`: {}", report.kind(), fields.join(", "))
}

/// A value without JSON's quotes around a string.
fn plain(value: &serde_json::Value) -> String {
    match value {
        serde_json::Value::String(s) => s.clone(),
        other => other.to_string(),
    }
}

fn value(v: Option<&str>) -> String {
    v.map_or_else(|| "none".to_owned(), |v| format!("`{v}`"))
}

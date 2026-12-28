//! Installing the factory's shipped defaults into the repository's factory space (RFC 0013,
//! "Installing the shipped defaults"). Each shipped text is compared with the text of the same
//! part in the factory space, with RFC 0006's states and its list of shipped hashes: a missing
//! part gets the current default with a `factoryChange` of source `shipped-default`, an earlier
//! default is replaced by it only with `update`, and a team's text or a retired role is never
//! touched. The merge gate's workflow is the one file it still writes, into
//! `.github/workflows/merge-gate.yml` of the checkout, since the forge runs only files.
//!
//! "Identical" compares the part's text as a file holds it: LF line endings, a role with its
//! `prime` block as front matter, and the merge gate's rules and schema as the TOML and JSON inside
//! the fenced block their part holds. Every part is read before any is written.

use std::path::Path;

use nexus_flow_store::factory::install::{installed, texts, write_default, Installed};
use nexus_flow_store::opened::Opened;

use super::factory::{create, read, Defaults, FileReport, InstallError};
use super::shipped::State;
use crate::engine::Error;

/// Where the merge gate's workflow goes, relative to the checkout's root.
pub const WORKFLOW: &str = ".github/workflows/merge-gate.yml";

/// The workflow's path in the shipped list.
const WORKFLOW_SHIPPED: &str = "merge-gate/github-workflow.yml";

/// The part a shipped path installs into, and the language of the fenced block that holds its
/// text in the part, for the merge gate's rules and schema; `None` for a path that is no part.
pub fn part_of(path: &str) -> Option<(String, Option<&'static str>)> {
    let part = match path {
        "FACTORY.md" => ("factory".to_owned(), None),
        "CONFIG.md" => ("config".to_owned(), None),
        "status-note.md" => ("status-note".to_owned(), None),
        "merge-gate/prompt.md" => ("merge-gate-prompt".to_owned(), None),
        "merge-gate/gate.toml" => ("merge-gate-rules".to_owned(), Some("toml")),
        "merge-gate/verdict.schema.json" => ("merge-gate-schema".to_owned(), Some("json")),
        _ => {
            let name = path.strip_prefix("roles/")?.strip_suffix(".md")?;
            (format!("role:{name}"), None)
        }
    };
    Some(part)
}

/// `text` as its part holds it: inside a fenced block of `fence`, when it has one.
pub fn fenced(text: &str, fence: Option<&str>) -> String {
    match fence {
        Some(lang) => format!("```{lang}\n{}```\n", text.replace("\r\n", "\n")),
        None => text.to_owned(),
    }
}

/// The text inside the fenced block of `fence` that `markdown` is as a whole; `markdown` itself
/// when it is no such block.
pub fn unfenced(markdown: &str, fence: Option<&str>) -> String {
    let Some(lang) = fence else {
        return markdown.to_owned();
    };
    markdown
        .strip_prefix(&format!("```{lang}\n"))
        .and_then(|rest| rest.strip_suffix("```\n"))
        .filter(|inner| !inner.contains("\n```"))
        .map(str::to_owned)
        .unwrap_or_else(|| markdown.to_owned())
}

/// One part in `install`'s report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PartReport {
    /// The part, as a proposal's target names it: `factory`, `role:pm`, …
    pub part: String,
    pub state: State,
}

/// What `install` reports: the shipped parts in bytewise order, and the merge gate's workflow,
/// empty without a checkout.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Report {
    pub parts: Vec<PartReport>,
    pub files: Vec<FileReport>,
}

/// Installs `defaults` into the factory space of `opened`'s repository space, and the workflow
/// into the checkout at `root` when one is given.
pub async fn install(
    opened: &Opened,
    defaults: &Defaults,
    root: Option<&Path>,
    update: bool,
) -> Result<Report, Error> {
    let shipped = defaults.shipped();
    let paths = parts(defaults);
    let targets: Vec<&str> = paths.iter().map(|(_, part, _)| part.as_str()).collect();
    let found = installed(opened, &targets).await?;
    let plan = planned(defaults, paths, found, update);
    let mut files = Vec::new();
    let mut workflow = None;
    if let Some(root) = root {
        let file = root.join(WORKFLOW);
        let bytes = read(&file).map_err(Error::Install)?;
        if let Some(state) = shipped.state(WORKFLOW_SHIPPED, bytes.as_deref(), update) {
            files.push(FileReport {
                path: WORKFLOW.to_owned(),
                state,
            });
            workflow = Some((file, state));
        }
    }
    for (path, part, fence, state) in &plan {
        let why = match state {
            State::Written => "The shipped default.",
            State::Updated => "The current shipped default, in place of an earlier one.",
            _ => continue,
        };
        let Some(text) = defaults.text(path) else {
            continue;
        };
        let text = String::from_utf8_lossy(text);
        write_default(opened, part, &fenced(&text, *fence), why).await?;
    }
    if let (Some((file, state)), Some(text)) = (workflow, defaults.text(WORKFLOW_SHIPPED)) {
        let written = match state {
            State::Written => create(&file, text),
            State::Updated => std::fs::write(&file, text),
            _ => Ok(()),
        };
        written.map_err(|source| Error::Install(InstallError { path: file, source }))?;
    }
    Ok(Report {
        parts: reported(plan),
        files,
    })
}

/// The state each shipped part has in the factory space of `opened`'s repository space, as
/// `install` without `update` would report it, without writing anything. Anyone who holds the
/// factory space may read it.
pub async fn states(opened: &Opened, defaults: &Defaults) -> Result<Vec<PartReport>, Error> {
    let paths = parts(defaults);
    let targets: Vec<&str> = paths.iter().map(|(_, part, _)| part.as_str()).collect();
    let found = texts(opened, &targets).await?;
    Ok(reported(planned(defaults, paths, found, false)))
}

/// A shipped path, the part it installs into, and the fence of its text in the part.
type ShippedPart<'d> = (&'d str, String, Option<&'static str>);

/// Every shipped path that installs into a part.
fn parts(defaults: &Defaults) -> Vec<ShippedPart<'_>> {
    defaults
        .shipped()
        .paths()
        .filter_map(|path| part_of(path).map(|(part, fence)| (path, part, fence)))
        .collect()
}

/// Each shipped part with its state, given the text `found` for it.
fn planned<'d>(
    defaults: &'d Defaults,
    paths: Vec<ShippedPart<'d>>,
    found: Vec<Option<Installed>>,
    update: bool,
) -> Vec<(&'d str, String, Option<&'static str>, State)> {
    let shipped = defaults.shipped();
    let mut plan = Vec::new();
    for ((path, part, fence), found) in paths.into_iter().zip(found) {
        let state = match &found {
            Some(text) if text.retired => Some(State::Retired),
            Some(text) => {
                let bytes = unfenced(&text.markdown, fence);
                shipped.state(path, Some(bytes.as_bytes()), update)
            }
            None => shipped.state(path, None, update),
        };
        if let Some(state) = state {
            plan.push((path, part, fence, state));
        }
    }
    plan
}

/// The parts of `plan` with their states, in bytewise order of part.
fn reported(plan: Vec<(&str, String, Option<&'static str>, State)>) -> Vec<PartReport> {
    let mut parts: Vec<PartReport> = plan
        .into_iter()
        .map(|(_, part, _, state)| PartReport { part, state })
        .collect();
    parts.sort_by(|a, b| a.part.cmp(&b.part));
    parts
}

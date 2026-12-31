//! The move of a repository's decision files (RFC 0008, "The decision files"; RFC 0003,
//! "Migration"). [`move_files`] reads `factory/decisions/` from the commit the base branch points
//! at, not from the working tree: a decision on an unmerged branch is not one the team made yet.
//! It writes each file that has no migration record yet as one decision, in one change of its own
//! with the file's record, so a second run moves only the files merged since.
//!
//! The files are written older first: in the order of their names, which start with their date,
//! and each after the files of the folder it supersedes, so a supersession always finds the
//! decision it names. A file is mapped by RFC 0003's table: its name without `.md` is the handle;
//! the heading gives the date, the ticket part and the title; the four required fields and the
//! topics give theirs; every other line is the body. A `Supersedes:` name the folder holds becomes
//! a supersession, and the line leaves the body. A line that names a file the folder does not hold
//! stays in the body as written, and each such name is reported as `unresolved_supersedes`.
//!
//! A file that is no decision RFC 0003 takes stops the move with [`DecisionFilesError::Invalid`]:
//! the files before it stay moved, and nothing of it is written.

mod git;
mod parse;

use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

use nexus_flow_store::migration::decision_files::{self, FileDecision, FileDecisionError};
use nexus_flow_store::opened::Opened;

use parse::ParsedFile;

/// The folder the decision files live in, from the repository's root.
pub const FOLDER: &str = "factory/decisions";

/// What [`move_files`] moved.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Moved {
    /// The paths of the files moved, in the order they were written.
    pub files: Vec<String>,
    /// The run report's `unresolved_supersedes` entries, in the order of the files.
    pub unresolved: Vec<UnresolvedSupersedes>,
}

/// A `Supersedes:` name of a moved file that the folder does not hold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnresolvedSupersedes {
    /// The handle of the decision that names it.
    pub decision: String,
    /// The file name it names.
    pub names: String,
}

/// Why the decision files could not all be moved. The files moved before it stay moved.
#[derive(Debug)]
pub enum DecisionFilesError {
    /// The move runs without a checkout git can read. Nothing is written.
    NoGit,
    /// The file at `path` is no decision RFC 0003 takes; `rule` says why. Nothing of it is written.
    Invalid { path: String, rule: &'static str },
    /// The store refused or failed a file's write.
    Write(FileDecisionError),
}

impl std::fmt::Display for DecisionFilesError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            DecisionFilesError::NoGit => write!(
                f,
                "the move cannot read the base branch from the checkout's git, so it cannot read the decision files"
            ),
            DecisionFilesError::Invalid { path, rule } => {
                write!(
                    f,
                    "decision_file_invalid: the decision file {path} is refused: {rule}; fix it on the base branch, and nxs migrate carries the run on"
                )
            }
            DecisionFilesError::Write(e) => e.fmt(f),
        }
    }
}

impl std::error::Error for DecisionFilesError {}

impl From<FileDecisionError> for DecisionFilesError {
    fn from(e: FileDecisionError) -> Self {
        match e {
            FileDecisionError::Invalid { path, rule } => DecisionFilesError::Invalid { path, rule },
            e => DecisionFilesError::Write(e),
        }
    }
}

impl From<nexus_flow_store::migration::replay::ReplayError> for DecisionFilesError {
    fn from(e: nexus_flow_store::migration::replay::ReplayError) -> Self {
        DecisionFilesError::Write(e.into())
    }
}

/// Moves every decision file of the base branch that has no record yet into the repository space
/// of `opened`, for the run `run`, its records at the positions from `from` on.
pub async fn move_files(
    opened: &Opened,
    run: &str,
    from: i64,
) -> Result<Moved, DecisionFilesError> {
    files(opened, Some(run), from).await
}

/// What [`move_files`] would move now, writing nothing: the files that have no record yet, and
/// their unresolved `Supersedes:` names (`nxs migrate --check`).
pub async fn planned(opened: &Opened) -> Result<Moved, DecisionFilesError> {
    files(opened, None, 0).await
}

/// [`move_files`] for the run `run`, or [`planned`] without one.
async fn files(opened: &Opened, run: Option<&str>, from: i64) -> Result<Moved, DecisionFilesError> {
    let checkout = opened.checkout().ok_or(DecisionFilesError::NoGit)?;
    let Some(commit) =
        git::base_commit(&checkout.path, &checkout.base).map_err(|()| DecisionFilesError::NoGit)?
    else {
        return Ok(Moved::default());
    };
    let files =
        git::files(&checkout.path, &commit, FOLDER).map_err(|()| DecisionFilesError::NoGit)?;
    let mut parsed: BTreeMap<String, (git::FolderFile, Result<ParsedFile, &'static str>)> =
        BTreeMap::new();
    for file in files {
        let read = parse::parse(&file.text);
        parsed.insert(file.name.clone(), (file, read));
    }
    let mut moved = Moved::default();
    let mut position = from;
    for name in order(&parsed) {
        let path = format!("{FOLDER}/{name}");
        if decision_files::has_record(opened, &path).await? {
            continue;
        }
        let (file, read) = &parsed[&name];
        let read = read.as_ref().map_err(|rule| DecisionFilesError::Invalid {
            path: path.clone(),
            rule,
        })?;
        let own = handle(&name).to_owned();
        let mut supersedes = Vec::new();
        let mut unresolved = false;
        for older in &read.supersedes {
            match parsed.get(older) {
                Some((_, Ok(older_file))) => {
                    supersedes.push((handle(older).to_owned(), older_file.title.clone()));
                }
                _ => {
                    unresolved = true;
                    moved.unresolved.push(UnresolvedSupersedes {
                        decision: own.clone(),
                        names: older.clone(),
                    });
                }
            }
        }
        let decision = FileDecision {
            path: path.clone(),
            blob: file.blob.clone(),
            handle: own,
            date: read.date.clone(),
            tickets: read.tickets.clone(),
            title: read.title.clone(),
            decided_by: read.decided_by.clone(),
            why: read.why.clone(),
            instead_of: read.instead_of.clone(),
            body: read.body(unresolved),
            topics: read.topics.clone(),
            supersedes,
        };
        if let Some(run) = run {
            decision_files::write(opened, run, position, &decision).await?;
        }
        position += 1;
        moved.files.push(path);
    }
    Ok(moved)
}

/// The decision files of one commit, as `nxs factory import` writes them (RFC 0013, "Migration"):
/// each mapped as [`move_files`] maps it, in the order it writes them.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ImportPlan {
    pub decisions: Vec<FileDecision>,
}

/// Maps every decision file of `factory/decisions/` at `commit` in the checkout at `root`, writing
/// nothing; a file RFC 0003 would not take is refused, each such file's path and rule written as
/// `<path>: <rule>`, all of them at once, so an import writes nothing while one is refused.
pub fn plan_import(root: &Path, commit: &str) -> Result<ImportPlan, ImportRefused> {
    let files = git::files(root, commit, FOLDER).map_err(|()| ImportRefused::NoGit)?;
    let mut parsed: BTreeMap<String, (git::FolderFile, Result<ParsedFile, &'static str>)> =
        BTreeMap::new();
    for file in files {
        let read = parse::parse(&file.text);
        parsed.insert(file.name.clone(), (file, read));
    }
    let mut plan = ImportPlan::default();
    let mut refused = Vec::new();
    for name in order(&parsed) {
        let path = format!("{FOLDER}/{name}");
        let (file, read) = &parsed[&name];
        let read = match read {
            Ok(read) => read,
            Err(rule) => {
                refused.push(format!("{path}: {rule}"));
                continue;
            }
        };
        let mut supersedes = Vec::new();
        let mut unresolved = false;
        for older in &read.supersedes {
            match parsed.get(older) {
                Some((_, Ok(older_file))) => {
                    supersedes.push((handle(older).to_owned(), older_file.title.clone()));
                }
                _ => unresolved = true,
            }
        }
        let decision = FileDecision {
            path: path.clone(),
            blob: file.blob.clone(),
            handle: handle(&name).to_owned(),
            date: read.date.clone(),
            tickets: read.tickets.clone(),
            title: read.title.clone(),
            decided_by: read.decided_by.clone(),
            why: read.why.clone(),
            instead_of: read.instead_of.clone(),
            body: read.body(unresolved),
            topics: read.topics.clone(),
            supersedes,
        };
        match decision_files::vet(&decision) {
            Err(FileDecisionError::Invalid { rule, .. }) => refused.push(format!("{path}: {rule}")),
            _ => plan.decisions.push(decision),
        }
    }
    match refused.is_empty() {
        true => Ok(plan),
        false => Err(ImportRefused::Files(refused)),
    }
}

/// Why [`plan_import`] refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ImportRefused {
    /// git could not read the commit.
    NoGit,
    /// These files, each as `<path>: <rule>`.
    Files(Vec<String>),
}

/// Writes each decision of `plan` whose handle the space of `opened` does not hold yet, older
/// first; with `write` false, writes nothing. Returns each decision's path and whether it was (or,
/// without `write`, would be) written: `false` for one the space holds already.
pub async fn write_import(
    opened: &Opened,
    plan: &ImportPlan,
    write: bool,
) -> Result<Vec<(String, bool)>, FileDecisionError> {
    let mut done = Vec::with_capacity(plan.decisions.len());
    for decision in &plan.decisions {
        let held = decision_files::holds_handle(opened, &decision.handle).await?;
        if !held && write {
            decision_files::write_imported(opened, decision).await?;
        }
        done.push((decision.path.clone(), !held));
    }
    Ok(done)
}

/// A decision file of the base branch, as verifying expects to find it moved.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExpectedFile {
    pub path: String,
    pub handle: String,
    pub title: String,
}

/// Every decision file of the base branch that RFC 0003 takes, by path (RFC 0008, "Verifying").
pub async fn expected(opened: &Opened) -> Result<Vec<ExpectedFile>, DecisionFilesError> {
    let checkout = opened.checkout().ok_or(DecisionFilesError::NoGit)?;
    let Some(commit) =
        git::base_commit(&checkout.path, &checkout.base).map_err(|()| DecisionFilesError::NoGit)?
    else {
        return Ok(Vec::new());
    };
    let files =
        git::files(&checkout.path, &commit, FOLDER).map_err(|()| DecisionFilesError::NoGit)?;
    let mut expected = Vec::new();
    for file in files {
        if let Ok(read) = parse::parse(&file.text) {
            expected.push(ExpectedFile {
                path: format!("{FOLDER}/{}", file.name),
                handle: handle(&file.name).to_owned(),
                title: read.title,
            });
        }
    }
    expected.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(expected)
}

/// The handle of the file `name`: its name without `.md`.
fn handle(name: &str) -> &str {
    name.strip_suffix(".md").unwrap_or(name)
}

/// The names of `files` in the order the move writes them: by name, each after the files of the
/// folder it supersedes.
fn order<T>(files: &BTreeMap<String, (T, Result<ParsedFile, &'static str>)>) -> Vec<String> {
    fn visit<T>(
        name: &str,
        files: &BTreeMap<String, (T, Result<ParsedFile, &'static str>)>,
        seen: &mut BTreeSet<String>,
        out: &mut Vec<String>,
    ) {
        if !seen.insert(name.to_owned()) {
            return;
        }
        if let Some((_, Ok(file))) = files.get(name) {
            for older in &file.supersedes {
                if files.contains_key(older) {
                    visit(older, files, seen, out);
                }
            }
        }
        out.push(name.to_owned());
    }
    let mut seen = BTreeSet::new();
    let mut out = Vec::with_capacity(files.len());
    for name in files.keys() {
        visit(name, files, &mut seen, &mut out);
    }
    out
}

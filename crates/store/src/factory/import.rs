//! `nxs factory import [--base <ref>] [--check] [--skip <path> …]` (RFC 0013, "Migration";
//! NXS-639): reads the `factory/` folder from the base branch's commit, never the working tree,
//! and writes each text into the repository's factory space.
//!
//! - A part the space holds no text for gets the file's text, with a `factoryChange` of source
//!   `import` whose reason names the commit (`imported`).
//! - A part holding a text nexus-flow shipped gets it too (`replaced`). Which texts those are
//!   is the seam's, which holds the shipped list, so the caller tells it with `shipped`.
//! - A part holding the file's text is left (`unchanged`).
//! - A part holding any other text is never overwritten: it gets a proposal of the file's text
//!   (`differs`), and no second one while that one is open.
//! - GENESIS, while the factory space holds none, is proposed too when the repository space's
//!   copy holds another text than the file (`differs`, noted `repository_space_genesis_differs`):
//!   someone edited it there since the commit, and a person chooses.
//!
//! A file named with `--skip` is `skipped`. `GOALS.md`, the decisions and any file that maps to
//! no part are `not_imported` here: the seam imports the decisions after the texts, through the
//! migration's mapping of a decision file. A file whose text the rich text cannot hold (HTML, an image) or a
//! role whose front matter is no `prime` block refuses the whole import before anything is
//! written. Texts are compared in their rendered form, so a table's padding is no difference
//! ([`super::compare`]).
//!
//! `--check` writes nothing. It reports each file whose text the space does not hold, and the
//! seam fails on any. A text the space holds with no file in `factory/` is not compared: the
//! shipped defaults of parts a team never wrote stay as they are. It is listed as `space_only`,
//! for information.

use std::path::{Path, PathBuf};

use pulldown_cmark::{Event, Options, Parser, Tag};

use super::change::{self, Record};
use super::compare::same_rendered;
use super::guard::PARTS;
use super::proposal::{self, needs_a_person, NewProposal, ProposalError, ProposalStatus};
use super::read;
use super::text::{self, fenced, file_form, valid_role, Target};
use crate::git::git;
use crate::members::prime_block;
use crate::opened::Opened;

/// What became of one file of `factory/`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum State {
    /// The space held no text for it; the file's text was written.
    Imported,
    /// The space held a text nexus-flow shipped; the file's text was written over it.
    Replaced,
    /// The space holds the file's text.
    Unchanged,
    /// The space holds a team's other text; a proposal of the file's text is open.
    Differs,
    /// Named with `--skip`.
    Skipped,
    /// No part holds it: `GOALS.md`, a decision, or a file no part maps to.
    NotImported,
}

impl State {
    /// The state's name in the report.
    pub fn as_str(self) -> &'static str {
        match self {
            State::Imported => "imported",
            State::Replaced => "replaced",
            State::Unchanged => "unchanged",
            State::Differs => "differs",
            State::Skipped => "skipped",
            State::NotImported => "not_imported",
        }
    }
}

/// One file of `factory/` in the report.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Imported {
    /// Relative to `factory/`, such as `roles/pm.md`.
    pub path: String,
    /// The part it maps to, as a proposal's `target` writes it; `None` for one it maps to none.
    pub target: Option<String>,
    pub state: State,
    /// For [`State::Differs`], the key of the open proposal of the file's text.
    pub proposal: Option<String>,
    /// Why a part the space held no text for was proposed instead of written:
    /// `repository_space_genesis_differs` for a GENESIS the repository space holds with another
    /// text than the file, edited there since the commit.
    pub note: Option<&'static str>,
}

/// The note of a GENESIS the repository space holds with another text than the file.
pub const GENESIS_DIFFERS: &str = "repository_space_genesis_differs";

/// What an import, or its check, reports.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Report {
    /// Every file of `factory/` at `commit`, ordered bytewise by path.
    Imported {
        commit: String,
        files: Vec<Imported>,
    },
    /// How many files were compared, the paths of those whose text the space does not hold, and
    /// the parts the space holds that no file at the commit maps to, for information.
    Checked {
        commit: String,
        checked: usize,
        differences: Vec<String>,
        space_only: Vec<String>,
    },
}

/// What [`import`] is asked.
pub struct Request<'a> {
    /// The commit to read, by any name git takes; the checkout's base branch when `None`.
    pub base: Option<&'a str>,
    /// Compare only, writing nothing.
    pub check: bool,
    /// The files not to import, relative to `factory/` or to the checkout.
    pub skip: &'a [String],
}

/// Imports `factory/` from the base branch of `opened`'s checkout into its factory space, or
/// checks it with `request.check`. `shipped(target, markdown)` says whether a part's text as it
/// stands is one nexus-flow shipped, which the file's text then replaces.
pub async fn import(
    opened: &Opened,
    request: Request<'_>,
    shipped: &dyn Fn(&Target, &str) -> bool,
) -> Result<Report, ProposalError> {
    let (root, commit) = commit(opened, request.base)?;
    let skip: Vec<&str> = request
        .skip
        .iter()
        .map(|p| p.strip_prefix("factory/").unwrap_or(p))
        .collect();
    let mut files: Vec<(String, Option<Target>)> = list(&root, &commit)
        .into_iter()
        .map(|path| {
            let target = target_of(&path);
            (path, target)
        })
        .collect();
    files.sort_by(|a, b| a.0.cmp(&b.0));

    // Every text to import, read and vetted before anything is written.
    let mut texts: Vec<(usize, Target, String)> = Vec::new();
    let mut refused = Vec::new();
    for (i, (path, target)) in files.iter().enumerate() {
        let Some(target) = target else { continue };
        if skip.contains(&path.as_str()) {
            continue;
        }
        let bytes = blob(&root, &commit, path).unwrap_or_default();
        let Ok(file) = String::from_utf8(bytes) else {
            refused.push(format!("factory/{path}: it is not UTF-8 text"));
            continue;
        };
        let markdown = file_form(&fenced(&file, target.fence()));
        match vet(target, &markdown) {
            Ok(()) => texts.push((i, target.clone(), text::rendered(target, &markdown))),
            Err(why) => refused.push(format!("factory/{path}{why}")),
        }
    }
    if !refused.is_empty() {
        return Err(ProposalError::ImportRefused { files: refused });
    }

    let factory = read::factory(opened).await?;
    if request.check {
        let mut differences = Vec::new();
        for (i, target, markdown) in &texts {
            let current = text::find(opened, &factory, target).await?;
            if !current.is_some_and(|c| same_rendered(&file_form(&c.markdown), markdown)) {
                differences.push(format!("factory/{}", files[*i].0));
            }
        }
        let mapped: Vec<String> = files
            .iter()
            .filter_map(|(_, t)| t.as_ref().map(Target::to_string))
            .collect();
        let space_only = read::parts(opened)
            .await?
            .into_iter()
            .filter(|p| !p.retired && !mapped.contains(&p.target))
            .map(|p| p.target)
            .collect();
        return Ok(Report::Checked {
            commit,
            checked: texts.len(),
            differences,
            space_only,
        });
    }

    let (_, space) = proposal::repository(opened)?;
    needs_a_person(proposal::me(space).await?.1)?;
    let open = proposal::proposals(opened, Some(ProposalStatus::Open)).await?;
    let mut done: Vec<(usize, State, Option<String>, Option<&'static str>)> = Vec::new();
    for (i, target, markdown) in texts {
        let path = &files[i].0;
        let current = text::find_retired_too(opened, &factory, &target).await?;
        let retired = current
            .as_ref()
            .is_some_and(|c| text::is_retired(&target, &c.object));
        // A GENESIS edited in the repository space since the commit is the person's to choose.
        let mut note = None;
        if current.is_none() && target == Target::Genesis {
            let copy =
                crate::genesis_text::read(opened)
                    .await
                    .map_err(|e| ProposalError::Database {
                        message: e.to_string(),
                    })?;
            if copy.is_some_and(|g| !same_rendered(&file_form(&g.markdown), &markdown)) {
                note = Some(GENESIS_DIFFERS);
            }
        }
        let state = match &current {
            None if note.is_some() => State::Differs,
            None => State::Imported,
            Some(c) if same_rendered(&file_form(&c.markdown), &markdown) && !retired => {
                State::Unchanged
            }
            Some(c) if !retired && shipped(&target, &c.markdown) => State::Replaced,
            Some(_) => State::Differs,
        };
        let why = format!(
            "Imported from factory/{path} at commit {}.",
            &commit[..commit.len().min(12)]
        );
        let key = match state {
            State::Imported | State::Replaced => {
                let record = Record {
                    change: target.to_string(),
                    source: "import",
                    why,
                    proposal: None,
                    ticket: None,
                };
                change::write(
                    opened,
                    &factory,
                    &target,
                    current.as_ref(),
                    &markdown,
                    record,
                )
                .await?;
                None
            }
            State::Differs => {
                let name = target.to_string();
                let pending = open
                    .iter()
                    .find(|p| p.target == name && file_form(&p.body) == markdown);
                match pending {
                    Some(p) => Some(p.key.clone()),
                    None => {
                        let new = NewProposal {
                            target: name,
                            markdown: markdown.clone(),
                            why,
                            ticket: None,
                        };
                        Some(proposal::propose(opened, new).await?.key)
                    }
                }
            }
            _ => None,
        };
        done.push((i, state, key, note));
    }

    let files = files
        .into_iter()
        .enumerate()
        .map(|(i, (path, target))| {
            let (state, proposal, note) = match done.iter().find(|(at, ..)| *at == i) {
                Some((_, state, key, note)) => (*state, key.clone(), *note),
                None if target.is_some() && skip.contains(&path.as_str()) => {
                    (State::Skipped, None, None)
                }
                None => (State::NotImported, None, None),
            };
            Imported {
                target: target
                    .filter(|_| state != State::NotImported)
                    .map(|t| t.to_string()),
                path,
                state,
                proposal,
                note,
            }
        })
        .collect();
    Ok(Report::Imported { commit, files })
}

/// The checkout's root, and the commit an import of `base` reads: the commit `base` names, or
/// without one the base branch's newest.
pub fn commit(opened: &Opened, base: Option<&str>) -> Result<(PathBuf, String), ProposalError> {
    let checkout = opened
        .checkout()
        .ok_or(ProposalError::ImportNeedsACheckout)?;
    let root = checkout.path.clone();
    let commit = match base {
        Some(base) => resolve(&root, base),
        None => base_tip(&root, &checkout.base),
    }
    .ok_or_else(|| ProposalError::ImportBaseMissing {
        base: base.unwrap_or(&checkout.base).to_owned(),
    })?;
    Ok((root, commit))
}

/// The part the file at `path`, relative to `factory/`, holds; `None` for `GOALS.md`, the
/// decisions and any other file.
pub fn target_of(path: &str) -> Option<Target> {
    if let Some(name) = path
        .strip_prefix("roles/")
        .and_then(|p| p.strip_suffix(".md"))
    {
        return valid_role(name).then(|| Target::Role(name.to_owned()));
    }
    PARTS
        .iter()
        .map(|part| Target::Part(part))
        .chain([Target::Genesis])
        .find(|target| target.file() == path)
}

/// Why the rich text cannot hold `markdown` as the text of `target`, written after the file's
/// path: ` line <n>: …` or `: …`.
fn vet(target: &Target, markdown: &str) -> Result<(), String> {
    if target.fence().is_some() {
        return Ok(());
    }
    if let Some(line) = text::html_line_of(target, markdown) {
        return Err(format!(" line {line}: it holds HTML"));
    }
    if let Some(line) = image_line(markdown) {
        return Err(format!(" line {line}: it holds an image"));
    }
    if let Target::Role(_) = target {
        prime_block::parse(&target.to_string(), markdown)
            .map_err(|e| format!(": {}", e.message))?;
    }
    Ok(())
}

/// The first line of `markdown` that holds an image, counted from 1.
fn image_line(markdown: &str) -> Option<usize> {
    Parser::new_ext(
        markdown,
        Options::ENABLE_TABLES | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS,
    )
    .into_offset_iter()
    .find_map(|(event, range)| match event {
        Event::Start(Tag::Image { .. }) => Some(markdown[..range.start].matches('\n').count() + 1),
        _ => None,
    })
}

/// The commit `base` names; `None` when the local git holds none.
fn resolve(root: &Path, base: &str) -> Option<String> {
    let spec = format!("{base}^{{commit}}");
    let out = run(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            "--end-of-options",
            &spec,
        ],
    )?;
    let commit = String::from_utf8_lossy(&out).trim().to_owned();
    (!commit.is_empty()).then_some(commit)
}

/// The base branch's newest commit: its newest remote-tracking branch, or the local branch when
/// no remote-tracking branch of that name exists, so a commit nobody pushed is never taken for
/// it, as GENESIS is read ([`crate::genesis_text`]).
fn base_tip(root: &Path, base: &str) -> Option<String> {
    let pattern = format!("refs/remotes/*/{base}");
    let out = run(
        root,
        &[
            "for-each-ref",
            "--sort=-committerdate",
            "--count=1",
            "--format=%(refname)",
            &pattern,
        ],
    )?;
    let remote = String::from_utf8_lossy(&out).trim().to_owned();
    match remote.is_empty() {
        false => resolve(root, &remote),
        true => resolve(root, &format!("refs/heads/{base}")),
    }
}

/// The files under `factory/` at `commit`, relative to it.
fn list(root: &Path, commit: &str) -> Vec<String> {
    let Some(out) = run(
        root,
        &[
            "ls-tree",
            "-r",
            "-z",
            "--name-only",
            "--end-of-options",
            commit,
            "--",
            "factory/",
        ],
    ) else {
        return Vec::new();
    };
    String::from_utf8_lossy(&out)
        .split('\0')
        .filter_map(|p| p.strip_prefix("factory/"))
        .filter(|p| !p.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The bytes of `factory/<path>` at `commit`.
fn blob(root: &Path, commit: &str, path: &str) -> Option<Vec<u8>> {
    let spec = format!("{commit}:factory/{path}");
    run(root, &["cat-file", "blob", &spec])
}

fn run(dir: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let out = git(dir, args)?;
    out.status.success().then_some(out.stdout)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_file_maps_to_the_part_export_writes_it_to() {
        for path in [
            "FACTORY.md",
            "CONFIG.md",
            "status-note.md",
            "merge-gate/gate.toml",
            "merge-gate/prompt.md",
            "merge-gate/verdict.schema.json",
            "GENESIS.md",
            "roles/pm.md",
        ] {
            let target = target_of(path).unwrap_or_else(|| panic!("{path} maps to a part"));
            assert_eq!(target.file(), path);
        }
        for path in [
            "GOALS.md",
            "DECISIONS.md",
            "decisions/2026-11-14-x.md",
            "merge-gate/github-workflow.yml",
            "roles/Not A Role.md",
        ] {
            assert_eq!(target_of(path), None, "{path}");
        }
    }

    #[test]
    fn html_and_images_are_refused_with_their_line_and_a_fenced_part_is_not_read_as_markdown() {
        let config = Target::Part("config");
        assert_eq!(vet(&config, "# C\n\nFine.\n"), Ok(()));
        assert_eq!(
            vet(&config, "# C\n\n<b>no</b>\n"),
            Err(" line 3: it holds HTML".to_owned())
        );
        assert_eq!(
            vet(&config, "# C\n\nOne.\n\n![x](x.png)\n"),
            Err(" line 5: it holds an image".to_owned())
        );
        let gate = Target::Part("merge-gate-rules");
        assert_eq!(vet(&gate, &fenced("a = \"<b>\"\n", gate.fence())), Ok(()));
    }
}

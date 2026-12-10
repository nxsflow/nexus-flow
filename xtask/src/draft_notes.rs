//! `cargo xtask draft-notes X.Y.Z [--stable]` (NXS-359): the curated release notes of a version,
//! `release-notes/X.Y.Z.md`, one file from its first beta to its stable. The GitHub release body
//! of every beta and of the stable is that file; `release-notes/index.json`
//! ([`crate::release_index`]) lists what was published.
//!
//! The draft is a skeleton a person curates, from the fragments under `changes/` at `--head`, in
//! the owner's order:
//!
//! 1. `## New in this version`: one line per feature, breaking change and deprecation.
//! 2. One `## <title>` per feature and breaking change, titled after its fragment's file name:
//!    its summary, its problem and its use, and the migration of a breaking change.
//! 3. `## Fixed bugs`: the fixes whose bug the previous release of the same ring carried, and
//!    every security change. On the beta ring that is every fix whose `introduced` names a
//!    release; on the stable ring only those whose `introduced` names a stable, or a beta of a
//!    line no newer than the previous stable in the index. `introduced: cycle` drops out of both.
//! 4. `## Known issues`, each with its workaround; drafted as `- None known.`
//!
//! The next beta is `N` one above the highest `vX.Y.Z-beta.N` tag. The first beta writes the
//! skeleton and refuses to overwrite a file that exists. A later beta keeps the curated file and
//! writes only `## Changes since beta N-1`: one line per fragment added since that beta's tag.
//! `--stable` keeps the curated file too, redrafts its `## Fixed bugs` for the stable ring, and
//! drops the changes since a beta. Without a file, either writes the whole skeleton.
//! `internal` fragments appear nowhere.

use std::fs;
use std::path::{Path, PathBuf};

use anyhow::{bail, Context, Result};

use crate::fragments::{self, Fragment, Introduced, Kind, Section};
use crate::next_version::{self, git};
use crate::release_index::{self, Ring};
use crate::release_version::{self, Version};

/// The arguments of `cargo xtask draft-notes`.
#[derive(clap::Args, Debug)]
pub struct Args {
    /// The version whose notes to draft, `X.Y.Z`.
    pub version: String,
    /// Draft for the stable release of the version instead of its next beta.
    #[arg(long)]
    pub stable: bool,
    /// The commit whose fragments, index and tags are read.
    #[arg(long, default_value = "HEAD")]
    pub head: String,
    /// The directory of the notes and of `index.json`, relative to the repository root.
    #[arg(long, default_value = "release-notes")]
    pub dir: String,
}

/// What [`draft`] wrote.
#[derive(Debug)]
pub struct Drafted {
    /// The notes file, relative to the repository root.
    pub path: PathBuf,
    /// What it holds, such as `the notes of 0.700.0-beta.1`.
    pub summary: String,
}

const FIXED_BUGS: &str = "## Fixed bugs";
const CHANGES_SINCE_BETA: &str = "## Changes since beta";

/// Draft the notes of `args.version` in the repository at `root`.
pub fn draft(root: &Path, args: &Args) -> Result<Drafted> {
    let version = Version::parse(&args.version)
        .ok()
        .filter(|v| v.stage == release_version::Stage::Release)
        .with_context(|| format!("{:?} is not a version X.Y.Z", args.version))?;
    let fragments = read_fragments(root, &args.head)?;
    let path = PathBuf::from(format!("{}/{version}.md", args.dir));
    let file = root.join(&path);
    let existing = match file.exists() {
        true => Some(fs::read_to_string(&file).with_context(|| path.display().to_string())?),
        false => None,
    };

    let (text, summary) = if args.stable {
        let index = format!("{}/index.json", args.dir);
        let entries = read_index(root, &args.head, &index)?;
        let previous = release_index::previous(&entries, Ring::Stable, version);
        let fixed = fixed_bugs(&fragments, |v| {
            v.stage == release_version::Stage::Release || previous.is_some_and(|p| v.plain() <= p)
        })?;
        match existing {
            None => (
                skeleton(&fragments, &fixed, None),
                format!("the notes of the stable {version}"),
            ),
            Some(text) => {
                let mut blocks = blocks(&text);
                blocks.retain(|b| !b.starts_with(CHANGES_SINCE_BETA));
                let section = list(FIXED_BUGS, &fixed, "None.");
                match blocks.iter_mut().find(|b| heading(b) == FIXED_BUGS) {
                    Some(block) => *block = section,
                    None => blocks.push(section),
                }
                (
                    join(&blocks),
                    format!("the fixed bugs of the stable {version}"),
                )
            }
        }
    } else {
        let n = 1 + next_version::highest_number(root, next_version::Stage::Beta, &version)?;
        let beta = format!("{version}-beta.{n}");
        let fixed = fixed_bugs(&fragments, |_| true)?;
        let changes = match n {
            1 => None,
            _ => Some(changes_since_beta(
                root,
                &args.head,
                &version,
                n - 1,
                &fragments,
            )?),
        };
        match (existing, changes) {
            (None, changes) => (
                skeleton(&fragments, &fixed, changes),
                format!("the notes of {beta}"),
            ),
            (Some(_), None) => bail!(
                "{} exists: the first beta's skeleton is drafted once, and the file is curated \
                 from then on",
                path.display()
            ),
            (Some(text), Some(changes)) => {
                let mut blocks = blocks(&text);
                blocks.retain(|b| !b.starts_with(CHANGES_SINCE_BETA));
                blocks.push(changes);
                (join(&blocks), format!("the changes of {beta}"))
            }
        }
    };

    if let Some(dir) = file.parent() {
        fs::create_dir_all(dir).with_context(|| dir.display().to_string())?;
    }
    fs::write(&file, text).with_context(|| path.display().to_string())?;
    Ok(Drafted { path, summary })
}

/// `cargo xtask draft-notes`: draft, and say what was written.
pub fn run(root: &Path, args: &Args) -> Result<()> {
    let drafted = draft(root, args)?;
    println!("wrote {}: {}", drafted.path.display(), drafted.summary);
    Ok(())
}

/// Every fragment under `changes/` at `head`, sorted by path; each must pass the schema.
fn read_fragments(root: &Path, head: &str) -> Result<Vec<(String, Fragment)>> {
    let listing = git(
        root,
        &["ls-tree", "-z", "--name-only", head, "--", "changes/"],
    )?;
    let mut found = Vec::new();
    for path in listing.split('\0').filter(|p| next_version::is_fragment(p)) {
        let text = git(root, &["show", &format!("{head}:{path}")])?;
        let fragment =
            fragments::parse(&text).with_context(|| format!("malformed fragment {path}"))?;
        found.push((path.to_owned(), fragment));
    }
    found.sort_by(|a, b| a.0.cmp(&b.0));
    Ok(found)
}

/// The entries of the index at `head`; none without the file.
fn read_index(root: &Path, head: &str, index: &str) -> Result<Vec<release_index::Entry>> {
    let listed = git(root, &["ls-tree", "--name-only", head, "--", index])?;
    if listed.trim().is_empty() {
        return Ok(Vec::new());
    }
    let text = git(root, &["show", &format!("{head}:{index}")])?;
    release_index::parse(&text).with_context(|| index.to_owned())
}

/// The lines of `## Fixed bugs`: every fix whose `introduced` release `carried` accepts, and
/// every security change.
fn fixed_bugs(
    fragments: &[(String, Fragment)],
    carried: impl Fn(Version) -> bool,
) -> Result<Vec<String>> {
    let mut lines = Vec::new();
    for (path, fragment) in fragments {
        let listed = match (&fragment.kind, &fragment.introduced) {
            (Kind::Security, _) => true,
            (Kind::Fix, Some(Introduced::Version(v))) => carried(
                Version::parse(v)
                    .with_context(|| format!("{path}: introduced {v:?} names no release"))?,
            ),
            _ => false,
        };
        if listed {
            lines.push(one_line(&fragment.summary));
        }
    }
    Ok(lines)
}

/// `## Changes since beta <previous>`: one line per fragment added since its tag.
fn changes_since_beta(
    root: &Path,
    head: &str,
    version: &Version,
    previous: u64,
    fragments: &[(String, Fragment)],
) -> Result<String> {
    let tag = format!("v{version}-beta.{previous}");
    let added = next_version::added_paths(root, &tag, head)?;
    let lines: Vec<String> = fragments
        .iter()
        .filter(|(path, f)| f.kind != Kind::Internal && added.contains(path))
        .map(|(_, f)| one_line(&f.summary))
        .collect();
    Ok(list(
        &format!("{CHANGES_SINCE_BETA} {previous}"),
        &lines,
        "None.",
    ))
}

/// The whole skeleton, in the owner's order.
fn skeleton(fragments: &[(String, Fragment)], fixed: &[String], changes: Option<String>) -> String {
    let new: Vec<&(String, Fragment)> = fragments
        .iter()
        .filter(|(_, f)| matches!(f.kind, Kind::Feature | Kind::Breaking | Kind::Deprecation))
        .collect();
    let lines: Vec<String> = new.iter().map(|(_, f)| one_line(&f.summary)).collect();
    let mut blocks = vec![list("## New in this version", &lines, "None.")];
    for (path, fragment) in new.iter().filter(|(_, f)| f.kind != Kind::Deprecation) {
        let mut parts = vec![format!("## {}", title(path)), fragment.summary.clone()];
        for section in [Section::Problem, Section::Use] {
            parts.extend(fragment.section(section).map(str::to_owned));
        }
        if let Some(migration) = fragment.section(Section::Migration) {
            parts.push(format!("**Migration.** {migration}"));
        }
        blocks.push(parts.join("\n\n"));
    }
    blocks.push(list(FIXED_BUGS, fixed, "None."));
    blocks.push(list("## Known issues", &[], "None known."));
    blocks.extend(changes);
    join(&blocks)
}

/// A `## ` section with one `- ` line per entry, or `- <empty>` without any.
fn list(heading: &str, lines: &[String], empty: &str) -> String {
    let items: Vec<String> = match lines {
        [] => vec![format!("- {empty}")],
        lines => lines.iter().map(|l| format!("- {l}")).collect(),
    };
    format!("{heading}\n\n{}", items.join("\n"))
}

/// A summary on one line.
fn one_line(text: &str) -> String {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

/// `changes/a-thing-to-try.md` becomes `A thing to try`.
fn title(path: &str) -> String {
    let slug = path
        .rsplit('/')
        .next()
        .unwrap_or(path)
        .trim_end_matches(".md")
        .replace('-', " ");
    let mut chars = slug.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => slug,
    }
}

/// The text split before every `## ` line, each block without its trailing blank lines.
fn blocks(text: &str) -> Vec<String> {
    let mut blocks: Vec<Vec<&str>> = Vec::new();
    for line in text.lines() {
        match blocks.last_mut() {
            Some(block) if !line.starts_with("## ") => block.push(line),
            _ => blocks.push(vec![line]),
        }
    }
    blocks
        .into_iter()
        .map(|b| b.join("\n").trim_end().to_owned())
        .filter(|b| !b.is_empty())
        .collect()
}

/// The first line of a block.
fn heading(block: &str) -> &str {
    block.lines().next().unwrap_or_default().trim_end()
}

fn join(blocks: &[String]) -> String {
    let mut text = blocks.join("\n\n");
    text.push('\n');
    text
}

#[cfg(test)]
#[path = "draft_notes_tests.rs"]
mod tests;

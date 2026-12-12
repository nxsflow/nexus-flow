//! `cargo xtask commit-back --tag <tag> --date <YYYY-MM-DD> [--main <remote/branch>]` (NXS-360):
//! what a published beta or stable writes back to `main`, as NoCentralDB's
//! `scripts/release/commit-back.mjs` and `shipped-fragments.mjs` do. `release.yml`'s job
//! `commit-back` runs it in a fresh checkout of `main` and carries the result to `main` in a pull
//! request; a maintainer can run it by hand the same way. It writes the working tree and stages
//! what it wrote, and commits nothing. Rules:
//!
//! - **B0** It starts only from a clean working tree whose `HEAD` is `<main>`, and refuses a tag
//!   that is not a beta or stable, a tag that does not exist, and a date that is not
//!   `YYYY-MM-DD`, before anything is written.
//! - **B1** It adds the entry of the tag to `release-notes/index.json`
//!   ([`crate::release_index`]), keeping the entries in version order. The entry carries the
//!   relay the release needs (NXS-445, [`crate::relay`]): the `ncdb-relay` that `Cargo.lock` pins
//!   at the tag, with its protocol. A stable carries its last beta's relay, and one whose lock pins
//!   another is refused. The same entry already there changes nothing; a different entry for the
//!   version, its relay included, is refused, and an entry indexed before NXS-445 keeps having no
//!   relay. Every other entry is written back as it is.
//! - **B2** It writes `release-notes/X.Y.Z.md` as it stands at the tag, so every entry of the
//!   index has its notes on `main` (NXS-437): a patch version's notes live only on `release/X.Y`
//!   until its stable, and a later beta's may have changed there. A beta writes the file only when
//!   `main`'s copy differs; a tag without the file is refused. A stable also removes the fragments
//!   it shipped: those deleted on the release branch between the merge base of the
//!   tag and `<main>`, and the tag. A fragment on `main` is removed only when its content is the
//!   content that shipped; one that differs (edited on `main`, or a reused name) is kept and named.
//! - **B3** Before it returns, the index parses and every fragment left in `changes/` passes the
//!   schema. A failure in any step puts the working tree back as it was.
//!
//! It returns one line per thing it did.

use std::path::Path;

use anyhow::{bail, Context, Result};
use serde::Serialize;

use crate::changes;
use crate::next_version::{git, is_fragment};
use crate::relay::{self, Relay};
use crate::release_index;
use crate::release_version::{Stage, Version};

const INDEX: &str = "release-notes/index.json";

/// What [`commit_back`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    /// The published tag, `vX.Y.Z-beta.N` or `vX.Y.Z`.
    pub tag: String,
    /// The day it was published, `YYYY-MM-DD`.
    pub date: String,
    /// The branch the checkout must stand on, as `<remote>/<branch>`.
    pub main: String,
}

/// One entry of the index, in the order of its fields in the file.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
struct Row {
    version: String,
    stage: String,
    tag: String,
    date: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    relay: Option<Relay>,
}

#[derive(Serialize)]
struct Index {
    releases: Vec<Row>,
}

/// Write back what `opts.tag` published, into the checkout at `root`.
pub fn commit_back(root: &Path, opts: &Opts) -> Result<Vec<String>> {
    let version = check_start(root, opts)?;
    let mut did = Vec::new();
    let written = write(root, opts, &version, &mut did).and_then(|()| check_tree(root));
    if let Err(error) = written {
        return Err(restore(root, error));
    }
    Ok(did)
}

/// B0: the tag, the date and the checkout; nothing is written yet.
fn check_start(root: &Path, opts: &Opts) -> Result<Version> {
    let tag = &opts.tag;
    let version = Version::from_tag(tag)
        .ok()
        .filter(|v| !matches!(v.stage, Stage::Alpha(_)))
        .with_context(|| format!("{tag} is not a beta or release tag (vX.Y.Z-beta.N or vX.Y.Z)"))?;
    if git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("refs/tags/{tag}"),
        ],
    )
    .is_err()
    {
        bail!("the tag {tag} does not exist");
    }
    let d = opts.date.as_bytes();
    let shape = d.len() == 10
        && d.iter().enumerate().all(|(i, b)| {
            if i == 4 || i == 7 {
                *b == b'-'
            } else {
                b.is_ascii_digit()
            }
        });
    if !shape {
        bail!("--date {} is not YYYY-MM-DD", opts.date);
    }
    let dirty = git(root, &["status", "--porcelain"])?;
    if !dirty.trim().is_empty() {
        bail!(
            "the working tree is not clean ({}); nothing written",
            dirty
                .lines()
                .map(|l| l.get(3..).unwrap_or(l))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }
    let head = git(root, &["rev-parse", "HEAD"])?.trim().to_owned();
    let main = git(
        root,
        &[
            "rev-parse",
            "--verify",
            &format!("{}^{{commit}}", opts.main),
        ],
    )
    .with_context(|| format!("--main {} is not a commit", opts.main))?
    .trim()
    .to_owned();
    if head != main {
        bail!("HEAD {head} is not {} {main}; nothing written", opts.main);
    }
    Ok(version)
}

/// B1, B2.
fn write(root: &Path, opts: &Opts, version: &Version, did: &mut Vec<String>) -> Result<()> {
    did.push(index(root, opts, version)?);
    let notes = format!("release-notes/{}.md", version.plain());
    let text = git(root, &["show", &format!("{}:{notes}", opts.tag)])
        .with_context(|| format!("{notes} does not exist at {}", opts.tag))?;
    if version.stage != Stage::Release {
        if std::fs::read_to_string(root.join(&notes)).ok().as_deref() != Some(text.as_str()) {
            std::fs::write(root.join(&notes), text).with_context(|| format!("writing {notes}"))?;
            git(root, &["add", "--", &notes])?;
            did.push(format!("carried {notes} as it stands at {}", opts.tag));
        }
        return Ok(());
    }
    std::fs::write(root.join(&notes), text).with_context(|| format!("writing {notes}"))?;
    git(root, &["add", "--", &notes])?;
    did.push(format!("archived {notes} as it stands at {}", opts.tag));
    for (path, blob) in shipped(root, &opts.tag, &opts.main)? {
        if !root.join(&path).exists() {
            did.push(format!("absent {path}"));
            continue;
        }
        if git(root, &["hash-object", "--", &path])?.trim() != blob {
            did.push(format!(
                "kept {path}: it differs from the fragment {} shipped",
                opts.tag
            ));
            continue;
        }
        git(root, &["rm", "-q", "--", &path])?;
        did.push(format!("removed {path}"));
    }
    Ok(())
}

/// B1: the index entry of the tag, with the relay it needs. The entries there are written back
/// as they are, their relay included.
fn index(root: &Path, opts: &Opts, version: &Version) -> Result<String> {
    let path = root.join(INDEX);
    let text = std::fs::read_to_string(&path).with_context(|| format!("reading {INDEX}"))?;
    let entries = release_index::parse(&text).with_context(|| INDEX.to_owned())?;
    let doc: serde_json::Value = serde_json::from_str(&text)?;
    let field = |e: &serde_json::Value, k: &str| e[k].as_str().unwrap_or_default().to_owned();
    let mut rows: Vec<Row> = doc["releases"]
        .as_array()
        .map(|a| a.as_slice())
        .unwrap_or_default()
        .iter()
        .zip(&entries)
        .map(|(e, parsed)| Row {
            version: field(e, "version"),
            stage: field(e, "stage"),
            tag: field(e, "tag"),
            date: field(e, "date"),
            relay: parsed.relay.clone(),
        })
        .collect();
    let mut row = Row {
        version: version.to_string(),
        stage: if version.stage == Stage::Release {
            "release"
        } else {
            "beta"
        }
        .to_owned(),
        tag: opts.tag.clone(),
        date: opts.date.clone(),
        relay: None,
    };
    let there = rows.iter().find(|r| r.version == row.version).cloned();
    // An entry indexed before NXS-445 keeps having no relay: its value is never added later.
    if there
        .as_ref()
        .is_some_and(|t| t.relay.is_none() && *t == row)
    {
        return Ok(format!("{} is already indexed", opts.tag));
    }
    row.relay = Some(relay_of(root, opts, version, &entries)?);
    if let Some(there) = there {
        if there == row {
            return Ok(format!("{} is already indexed", opts.tag));
        }
        bail!(
            "{INDEX} already lists {} as {there:?}, not as {row:?}",
            row.version
        );
    }
    rows.push(row);
    let key = |r: &Row| Version::parse(&r.version).ok();
    rows.sort_by_key(key);
    let out = serde_json::to_string_pretty(&Index { releases: rows })? + "\n";
    std::fs::write(&path, out).with_context(|| format!("writing {INDEX}"))?;
    git(root, &["add", "--", INDEX])?;
    Ok(format!("indexed {}", opts.tag))
}

/// B1: the relay the tag's `Cargo.lock` pins. A stable carries its last beta's: one whose lock
/// pins another is refused.
fn relay_of(
    root: &Path,
    opts: &Opts,
    version: &Version,
    entries: &[release_index::Entry],
) -> Result<Relay> {
    let tag = &opts.tag;
    let lock = git(root, &["show", &format!("{tag}:Cargo.lock")])
        .with_context(|| format!("Cargo.lock does not exist at {tag}"))?;
    let relay = relay::from_lock(&lock).with_context(|| format!("Cargo.lock at {tag}"))?;
    if version.stage == Stage::Release {
        let beta = entries
            .iter()
            .filter(|e| e.version.plain() == version.plain() && e.version.stage != Stage::Release)
            .max_by_key(|e| e.version);
        if let Some((beta, Some(needs))) = beta.map(|b| (b.version, &b.relay)) {
            if *needs != relay {
                bail!(
                    "{tag} pins ncdb-relay {} (protocol {}), but its last beta {beta} needs \
                     {} (protocol {}): a stable carries its beta's relay",
                    relay.ncdb_relay,
                    relay.protocol,
                    needs.ncdb_relay,
                    needs.protocol
                );
            }
        }
    }
    Ok(relay)
}

/// B2: `(path, blob)` of every fragment deleted between the merge base of `tag` and `main`, and
/// `tag`, with the content of its last deletion, in path order.
fn shipped(root: &Path, tag: &str, main: &str) -> Result<Vec<(String, String)>> {
    let base = git(root, &["merge-base", tag, main])?.trim().to_owned();
    let log = git(
        root,
        &[
            "log",
            "--diff-filter=D",
            "--no-renames",
            "--raw",
            "--no-abbrev",
            "-z",
            "--format=",
            &format!("{base}..{tag}"),
            "--",
            "changes/",
        ],
    )?;
    let mut found: Vec<(String, String)> = Vec::new();
    let mut fields = log.split('\0');
    while let Some(meta) = fields.next() {
        let meta = meta.trim();
        if !meta.starts_with(':') {
            continue;
        }
        // `:<old mode> <new mode> <old blob> <new blob> D`, then the path.
        let blob = meta.split(' ').nth(2).unwrap_or_default().to_owned();
        let Some(path) = fields.next() else { break };
        // The log runs newest first: the first deletion seen is the last one.
        if is_fragment(path) && !found.iter().any(|(p, _)| p == path) {
            found.push((path.to_owned(), blob));
        }
    }
    found.sort();
    Ok(found)
}

/// B3.
fn check_tree(root: &Path) -> Result<()> {
    let text = std::fs::read_to_string(root.join(INDEX))?;
    release_index::parse(&text).with_context(|| INDEX.to_owned())?;
    changes::validate(root)?;
    Ok(())
}

/// Put the checkout back after a failure; it was clean before (B0).
fn restore(root: &Path, error: anyhow::Error) -> anyhow::Error {
    let reset = git(root, &["reset", "-q", "--hard", "HEAD"])
        .and_then(|_| git(root, &["clean", "-fdq", "--", "release-notes", "changes"]));
    match reset {
        Ok(_) => error.context("nothing written"),
        Err(e) => error.context(format!(
            "nothing committed, but putting the tree back failed ({e:#}): run git reset --hard \
             HEAD and git clean -fd -- release-notes changes"
        )),
    }
}

#[cfg(test)]
#[path = "commit_back_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "commit_back_relay_tests.rs"]
mod relay_tests;

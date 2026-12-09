//! The `changes` check (NXS-357): a PR that changes what a user gets adds a new fragment under
//! `changes/`, and every fragment there passes the schema in [`crate::fragments`]. It replaces
//! `changelog check`. The allowlist of paths that need no fragment and the label that waives one
//! live here and nowhere else; `.github/workflows/pr-checks.yml` only calls `cargo xtask changes
//! check` (a test holds the workflow to [`SKIP_LABEL`]).

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::fragments::{self, Fragment};

/// The label that waives the new-fragment rule (and with it the facade verdict) for a PR whose
/// change outside the allowlist has no product impact. It never waives the schema.
pub const SKIP_LABEL: &str = "skip-changes";

/// `changes check <base> [--labels a,b]`: the PR gate.
///
/// 1. Every fragment in `changes/` passes the schema, whatever the labels.
/// 2. Unless the PR carries [`SKIP_LABEL`]: when the PR touches a path outside the allowlist
///    ([`has_no_product_impact`]), it adds at least one new fragment; and when it touches a
///    consumed library surface, every fragment it adds or modifies states a `facade:` verdict.
pub fn check(root: &Path, base: &str, labels: &[String]) -> Result<()> {
    validate(root)?;
    let touched = git_diff_names(root, base, &["--no-renames"])?;
    if touched.is_empty() {
        // An empty diff is what a mis-wired base looks like; "nothing ships" would be vacuously
        // true.
        bail!("the diff against {base} is empty — there is nothing to judge; check the base ref");
    }
    if labels.iter().any(|l| l == SKIP_LABEL) {
        println!("changes: the `{SKIP_LABEL}` label waives the new fragment");
        return Ok(());
    }

    let added = git_diff_names(root, base, &["--no-renames", "--diff-filter=A"])?;
    if !added.iter().any(|p| is_fragment_path(p)) {
        let shipping: Vec<&str> = touched
            .iter()
            .map(String::as_str)
            .filter(|p| !has_no_product_impact(p))
            .collect();
        if shipping.is_empty() {
            println!(
                "changes: no fragment needed — none of the {} path(s) this PR touches ships",
                touched.len()
            );
            return Ok(());
        }
        const SHOWN: usize = 10;
        let mut named = shipping[..shipping.len().min(SHOWN)].join(", ");
        if shipping.len() > SHOWN {
            named.push_str(&format!(" and {} more", shipping.len() - SHOWN));
        }
        bail!(
            "this PR adds no new changes/*.md fragment, and it touches what ships: {named} — add \
             a new fragment (see changes/README.md); for a change without product impact a \
             maintainer can apply the `{SKIP_LABEL}` label"
        );
    }

    let written = git_diff_names(root, base, &["--diff-filter=ACMR"])?;
    enforce_explicit_facade_verdict(root, &written, &touched)
}

/// `changes validate`: parse every fragment in `changes/`. Returns how many there are.
pub fn validate(root: &Path) -> Result<usize> {
    let paths = fragment_paths(root)?;
    for path in &paths {
        read_fragment(root, path)?;
    }
    Ok(paths.len())
}

/// What `version set` checks before it bumps anything: every fragment follows the schema, and a
/// PATCH bump carries no `facade: breaking` fragment — a facade break ships only in a minor (the
/// break axis, spec §4.3/§4.4), the fragment-side mirror of the cargo-semver-checks gate.
pub fn before_version_set(root: &Path, next_version: &str) -> Result<()> {
    validate(root)?;
    let prev_version = crate::version::workspace_version(root)?;
    if !is_patch_bump(&prev_version, next_version)? {
        return Ok(());
    }
    for path in fragment_paths(root)? {
        if read_fragment(root, &path)?.facade == Some(fragments::Facade::Breaking) {
            let rel = path
                .strip_prefix(root)
                .unwrap_or(&path)
                .display()
                .to_string();
            bail!(
                "patch bump {prev_version} → {next_version} but {rel} says `facade: breaking` — \
                 a facade break ships only in a minor; bump the minor, or say `facade: changed` \
                 if the change is backward-compatible"
            );
        }
    }
    Ok(())
}

fn is_patch_bump(prev: &str, next: &str) -> Result<bool> {
    use crate::version::semver_components;
    let (pmaj, pmin, ppatch) = semver_components(prev)
        .with_context(|| format!("previous version {prev:?} is not plain SemVer"))?;
    let (nmaj, nmin, npatch) = semver_components(next)
        .with_context(|| format!("next version {next:?} is not plain SemVer"))?;
    Ok(nmaj == pmaj && nmin == pmin && npatch > ppatch)
}

/// Read and parse one fragment; the error names its repo-relative path.
pub fn read_fragment(root: &Path, path: &Path) -> Result<Fragment> {
    let rel = path
        .strip_prefix(root)
        .unwrap_or(path)
        .display()
        .to_string();
    let text = fs::read_to_string(path).with_context(|| format!("reading {rel}"))?;
    fragments::parse(&text).with_context(|| format!("malformed fragment {rel}"))
}

/// The fragments in `changes/`, sorted; `changes/README.md` and subdirectories are not fragments.
pub fn fragment_paths(root: &Path) -> Result<Vec<PathBuf>> {
    let dir = root.join("changes");
    if !dir.is_dir() {
        return Ok(Vec::new());
    }
    let mut paths: Vec<PathBuf> = fs::read_dir(&dir)
        .with_context(|| format!("reading {}", dir.display()))?
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.is_file())
        .filter(|p| p.extension().and_then(|x| x.to_str()) == Some("md"))
        .filter(|p| p.file_name().and_then(|n| n.to_str()) != Some("README.md"))
        .collect();
    paths.sort();
    Ok(paths)
}

/// When a PR touches a consumed library surface, every fragment it adds or modifies says what the
/// change does to the consumed contract: `facade: none | changed | breaking`. A behavioural break
/// behind unchanged signatures is invisible to cargo-semver-checks; an omitted verdict would be
/// indistinguishable from "checked, no impact" (6j6v.gmjd). `written` is the add/modify set (files
/// this opens); `touched` is every path on either side, deletions and both halves of a move
/// included, because removing a file from a surface is a contract change too.
fn enforce_explicit_facade_verdict(
    root: &Path,
    written: &[String],
    touched: &[String],
) -> Result<()> {
    let triggers: Vec<&str> = touched
        .iter()
        .map(String::as_str)
        .filter(|p| crate::facade::touches_consumed_surface(p))
        .collect();
    if triggers.is_empty() {
        return Ok(());
    }
    for rel in written.iter().filter(|p| is_fragment_path(p)) {
        if read_fragment(root, &root.join(rel))?.facade.is_none() {
            bail!(
                "this PR touches a consumed library surface ({}) but {rel} carries no `facade:` \
                 value — say which it is: `facade: none` (checked, the consumed contract does not \
                 move), `facade: changed` (the API moved, backward-compatible) or `facade: \
                 breaking` (a backward-incompatible change, a behavioural one included)",
                triggers.join(", ")
            );
        }
    }
    Ok(())
}

/// Paths whose change is no change to what a user gets: docs, the factory, tests, CI and the
/// repository's own tooling and prose. A PR that touches only these needs no fragment.
///
/// **The boundary is what ships, not the file type.** `crates/*/docs/guide/**` is compiled into
/// the binary and published, `docs/architecture/**` carries the diagrams those pages embed, and
/// `npm/mcp`'s README is in the published package. So this is an ALLOWLIST: every crate's `src/`,
/// the guide trees, `npm/`, `agent-sidecar/src`, `content/`, `install.sh`, `release/`, the
/// manifests, `LICENSE` and the feed need a fragment or the label. A new top-level directory is
/// red until someone decides what it is, and a new workflow that can publish is red until it is
/// named in [`SHIPS_THOUGH_BELOW_AN_EXEMPT_DIR`] (a test holds that).
///
/// **Exempt means "not what a user gets", not "safe to run".** `npm/mcp/test/**` runs inside the
/// `publish-npm` job and `content/test/**` inside `publish-content`, both with an OIDC token;
/// review looks at such a PR, and fork PRs wait for a maintainer's approval before any workflow
/// runs.
///
/// A `/`-terminated entry covers everything below that directory; any other entry is one file.
/// Entries under `crates/` would be unreachable — that tree is decided by the one shape in
/// [`has_no_product_impact`].
const NO_PRODUCT_IMPACT: &[&str] = &[
    // Specs, runbooks, reviews, RFCs. `docs/architecture/` and `docs/generated/` are carved out.
    "docs/",
    // The software factory's own texts and decision log: how work moves, not what ships.
    "factory/",
    // Build and release tooling, never linked into the binary. The files that DEFINE this gate
    // are carved out.
    "xtask/",
    "tests/",
    // CI. What can build, sign or publish is carved out below, by name.
    ".github/workflows/",
    // Tests of the npm shim, the agent sidecar and the content assembler; none is published.
    "npm/mcp/test/",
    "agent-sidecar/test/",
    "content/test/",
    // A sample embedding host, built by example-check.yml and never shipped.
    "examples/",
    // Repository prose. `README.md` rides in every release tarball as prose about the product,
    // not as product behaviour; a README typo is the archetypal first contribution.
    "README.md",
    "CONTRIBUTING.md",
    "AGENTS.md",
    "CLAUDE.md",
    "NEXUS_MEMORY.md",
    "changes/README.md",
    // Local tooling configuration.
    ".claude/",
    ".gitignore",
    ".envrc",
];

/// Below an exempt directory, but a change to what a user gets all the same.
const SHIPS_THOUGH_BELOW_AN_EXEMPT_DIR: &[&str] = &[
    // The diagrams the published docs embed.
    "docs/architecture/",
    // Rendered from the CLI's definitions; `docs check` already reds a hand edit.
    "docs/generated/",
    // Every workflow that can publish — `contents`, `id-token` or `packages: write`, or callable
    // by one. `every_publishing_workflow_is_carved_out` keeps this in step with the workflows.
    ".github/workflows/release.yml",
    ".github/workflows/alpha.yml",
    ".github/workflows/promote.yml",
    ".github/workflows/publish-content.yml",
    // The gate's own definition. Moving the boundary is a decision about what counts as product
    // impact, so it takes a fragment or the label, not a silent green.
    ".github/workflows/pr-checks.yml",
    "xtask/src/changes.rs",
    "xtask/src/fragments.rs",
    "xtask/src/facade.rs",
];

/// Whether a change to a repo-relative path is no change to what a user gets — see
/// [`NO_PRODUCT_IMPACT`]. Beside the list, one shape: a crate's integration tests
/// (`crates/<name>/tests/**`) — except for a consumed surface, whose tests pin a contract other
/// repositories build on.
fn has_no_product_impact(path: &str) -> bool {
    let covers = |entry: &&str| match entry.strip_suffix('/') {
        Some(_) => path.starts_with(entry),
        None => path == *entry,
    };
    if SHIPS_THOUGH_BELOW_AN_EXEMPT_DIR.iter().any(covers)
        || crate::facade::touches_consumed_surface(path)
    {
        return false;
    }
    if let Some(rest) = path.strip_prefix("crates/") {
        let mut segments = rest.splitn(3, '/');
        let (_crate, dir, below) = (segments.next(), segments.next(), segments.next());
        return dir == Some("tests") && below.is_some_and(|b| !b.is_empty());
    }
    NO_PRODUCT_IMPACT.iter().any(covers)
}

/// Whether a repo-relative path is a fragment: `changes/<name>.md`, not the README.
fn is_fragment_path(path: &str) -> bool {
    path.strip_prefix("changes/")
        .is_some_and(|name| name.ends_with(".md") && !name.contains('/') && name != "README.md")
}

/// `git diff --name-only <extra…> <base>...HEAD`: the PR's own changes since the merge base. The
/// base flows as an argv element, never through a shell.
fn git_diff_names(root: &Path, base: &str, extra: &[&str]) -> Result<Vec<String>> {
    let out = Command::new("git")
        .current_dir(root)
        .args(["diff", "--name-only"])
        .args(extra)
        .arg(format!("{base}...HEAD"))
        .output()
        .context("running git diff")?;
    if !out.status.success() {
        bail!(
            "git diff against {base} failed: {}",
            String::from_utf8_lossy(&out.stderr).trim()
        );
    }
    Ok(String::from_utf8_lossy(&out.stdout)
        .lines()
        .map(str::to_owned)
        .collect())
}

#[cfg(test)]
#[path = "changes_tests.rs"]
mod tests;

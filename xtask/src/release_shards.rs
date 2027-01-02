//! The release-profile tests in shards (NXS-705). `cargo test --all --release` built about 430 test
//! binaries with optimisation on one runner, 57 of its 70 minutes (#677). `ci.yml`'s
//! `tests-release` job runs the same tests in [`SHARDS`] jobs side by side instead.
//!
//! - Every shard runs `cargo test --workspace --release --no-fail-fast`, so it builds with the
//!   feature set of `cargo test --all`: cargo unifies features across the packages a command
//!   selects, and `-p <package>` alone would build, for example, the store without the
//!   `test-support` its own tests need. A shard picks its test targets with `--test <name>`, which
//!   runs the target of that name in every package that has one.
//! - The test-target names are sorted and cut into contiguous chunks of about equal numbers of
//!   binaries: building is about 80 % of the time, and a binary costs about the same as another. A
//!   name that two packages share counts twice.
//! - Shard 1 also runs the libraries' and binaries' own tests (`--lib --bins`), counted as
//!   binaries too, and the doctests, in a command of their own: cargo refuses `--doc` beside other
//!   target flags.
//!
//! `cargo xtask release-shards run <n>` runs shard n's commands, every one even when an earlier one
//! failed, as `--no-fail-fast` does inside one command. `cargo xtask release-shards check` proves,
//! fail-closed, that the shards together run every test target, every library's and binary's
//! tests and the doctests, each once, that they all build as `--all` does, and that `ci.yml`'s
//! matrix runs exactly these shards.

use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};
use serde::Deserialize;

/// How many jobs `ci.yml`'s `tests-release` matrix runs.
pub const SHARDS: usize = 6;

/// The job in `ci.yml` that runs the shards, and the command its step runs.
pub const JOB: &str = "tests-release";
pub const STEP_RUN: &str = "cargo xtask release-shards run ${{ matrix.shard }}";

/// A target of a workspace package, as `cargo metadata --no-deps` lists it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub package: String,
    pub name: String,
    pub kind: String,
}

/// One shard: whether it runs the libraries' and binaries' own tests and the doctests, and the
/// test targets it runs by name.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Shard {
    pub number: usize,
    pub units: bool,
    pub doc: bool,
    pub tests: Vec<String>,
    /// The test binaries this shard builds, the measure of its size.
    pub binaries: usize,
}

/// The shards of `targets`.
pub fn plan(_targets: &[Target], _shards: usize) -> Result<Vec<Shard>> {
    Ok(Vec::new())
}

/// The cargo commands (arguments after `cargo`) shard `shard` runs, in order.
pub fn commands(_shard: &Shard) -> Vec<Vec<String>> {
    Vec::new()
}

/// Proves that `shards` together run every target of `targets` as `cargo test --all --release`
/// does, each once; returns a line that says what they cover.
pub fn check_plan(_targets: &[Target], _shards: &[Shard]) -> Result<String> {
    bail!("not built yet")
}

/// Proves that `ci.yml` (its text) runs exactly [`SHARDS`] shards of [`JOB`] with [`STEP_RUN`],
/// without stopping the others when one fails, and runs no other release-profile test.
pub fn check_workflow(_ci: &str) -> Result<()> {
    bail!("not built yet")
}

#[derive(Deserialize)]
struct Metadata {
    packages: Vec<Package>,
}

#[derive(Deserialize)]
struct Package {
    name: String,
    targets: Vec<RawTarget>,
}

#[derive(Deserialize)]
struct RawTarget {
    name: String,
    kind: Vec<String>,
}

/// Every target of every workspace package.
pub fn targets(root: &Path) -> Result<Vec<Target>> {
    let output = Command::new(cargo())
        .args(["metadata", "--format-version", "1", "--no-deps"])
        .current_dir(root)
        .output()
        .context("running cargo metadata")?;
    if !output.status.success() {
        bail!(
            "cargo metadata failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
    }
    let metadata: Metadata =
        serde_json::from_slice(&output.stdout).context("reading cargo metadata")?;
    let mut targets = Vec::new();
    for package in metadata.packages {
        for target in package.targets {
            for kind in target.kind {
                targets.push(Target {
                    package: package.name.clone(),
                    name: target.name.clone(),
                    kind,
                });
            }
        }
    }
    Ok(targets)
}

fn cargo() -> std::ffi::OsString {
    std::env::var_os("CARGO").unwrap_or_else(|| "cargo".into())
}

/// `cargo xtask release-shards check`.
pub fn check(root: &Path) -> Result<String> {
    let targets = targets(root)?;
    let shards = plan(&targets, SHARDS)?;
    let covered = check_plan(&targets, &shards)?;
    let ci = root.join(".github/workflows/ci.yml");
    let text = std::fs::read_to_string(&ci).with_context(|| format!("reading {}", ci.display()))?;
    check_workflow(&text)?;
    Ok(covered)
}

/// `cargo xtask release-shards list`: each shard's commands.
pub fn list(root: &Path) -> Result<String> {
    let shards = plan(&targets(root)?, SHARDS)?;
    let mut out = String::new();
    for shard in &shards {
        out.push_str(&format!(
            "shard {}: {} binaries, {} test targets\n",
            shard.number,
            shard.binaries,
            shard.tests.len()
        ));
        for command in commands(shard) {
            out.push_str(&format!("  cargo {}\n", command.join(" ")));
        }
    }
    Ok(out)
}

/// `cargo xtask release-shards run <n>`: runs shard n's commands, every one of them, and fails when
/// one failed.
pub fn run(root: &Path, number: usize) -> Result<()> {
    if number == 0 || number > SHARDS {
        bail!("there is no shard {number}: the shards are 1 to {SHARDS}");
    }
    let shards = plan(&targets(root)?, SHARDS)?;
    let shard = shards
        .iter()
        .find(|s| s.number == number)
        .with_context(|| format!("the plan has no shard {number}"))?;
    let mut failed = Vec::new();
    for command in commands(shard) {
        println!("==> cargo {}", command.join(" "));
        let status = Command::new(cargo())
            .args(&command)
            .current_dir(root)
            .status()
            .with_context(|| format!("running cargo {}", command.join(" ")))?;
        if !status.success() {
            failed.push(command.join(" "));
        }
    }
    if !failed.is_empty() {
        bail!("shard {number}: failed: cargo {}", failed.join("; cargo "));
    }
    Ok(())
}

/// How many packages have a test target of each name.
fn test_names(targets: &[Target]) -> BTreeMap<String, usize> {
    let mut names = BTreeMap::new();
    for t in targets.iter().filter(|t| t.kind == "test") {
        *names.entry(t.name.clone()).or_insert(0) += 1;
    }
    names
}

#[cfg(test)]
#[path = "release_shards_tests.rs"]
mod tests;

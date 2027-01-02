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

/// The target kinds whose own tests `--lib --bins` runs, each one test binary.
const UNIT_KINDS: &[&str] = &[
    "lib",
    "rlib",
    "dylib",
    "cdylib",
    "staticlib",
    "proc-macro",
    "bin",
];

/// The target kinds `cargo test` runs nothing of.
const NOT_TESTED: &[&str] = &["custom-build"];

/// The library kinds whose doctests `--doc` runs.
const DOC_KINDS: &[&str] = &["lib", "rlib", "dylib", "proc-macro"];

/// The shards of `targets`: the test-target names in sorted order, cut into `shards` contiguous
/// chunks of about equal numbers of binaries, shard 1 with the unit binaries and the doctests.
/// A target kind the plan does not know, such as an example or a bench, is refused.
pub fn plan(targets: &[Target], shards: usize) -> Result<Vec<Shard>> {
    if shards == 0 {
        bail!("a plan needs at least one shard");
    }
    let mut units = 0;
    let mut doc = false;
    for t in targets {
        match t.kind.as_str() {
            "test" => {}
            k if UNIT_KINDS.contains(&k) => {
                units += 1;
                doc |= DOC_KINDS.contains(&k);
            }
            k if NOT_TESTED.contains(&k) => {}
            k => bail!(
                "{}'s target {} is of kind {k}, which the release shards do not know: \
                 cargo test --all would build or run it, so say in xtask/src/release_shards.rs \
                 which shard runs it",
                t.package,
                t.name
            ),
        }
    }
    let names = test_names(targets);
    let total: usize = units + names.values().sum::<usize>();
    let mut plan: Vec<Shard> = (1..=shards)
        .map(|number| Shard {
            number,
            ..Shard::default()
        })
        .collect();
    plan[0].units = units > 0;
    plan[0].doc = doc;
    plan[0].binaries = units;
    let mut before = units;
    for (name, weight) in names {
        // The chunk the middle of this name's binaries falls into: contiguous, and each chunk
        // about `total / shards` binaries.
        let middle = 2 * before + weight;
        let at = (middle * shards / (2 * total.max(1))).min(shards - 1);
        plan[at].tests.push(name);
        plan[at].binaries += weight;
        before += weight;
    }
    Ok(plan)
}

/// The arguments every shard's commands start with: the whole workspace, as `--all` selects it, so
/// cargo unifies the same features.
const BASE: [&str; 4] = ["test", "--workspace", "--release", "--no-fail-fast"];

/// The cargo commands (arguments after `cargo`) shard `shard` runs, in order.
pub fn commands(shard: &Shard) -> Vec<Vec<String>> {
    let base = || BASE.iter().map(|a| a.to_string()).collect::<Vec<_>>();
    let mut out = Vec::new();
    if shard.units || !shard.tests.is_empty() {
        let mut command = base();
        if shard.units {
            command.extend(["--lib".to_string(), "--bins".to_string()]);
        }
        for name in &shard.tests {
            command.extend(["--test".to_string(), name.clone()]);
        }
        out.push(command);
    }
    if shard.doc {
        let mut command = base();
        command.push("--doc".to_string());
        out.push(command);
    }
    out
}

/// Proves that `shards` together run every target of `targets` as `cargo test --all --release`
/// does, each once; returns a line that says what they cover.
pub fn check_plan(targets: &[Target], shards: &[Shard]) -> Result<String> {
    let names = test_names(targets);
    let has_units = targets
        .iter()
        .any(|t| UNIT_KINDS.contains(&t.kind.as_str()));
    let has_doc = targets.iter().any(|t| DOC_KINDS.contains(&t.kind.as_str()));
    let mut seen: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    let (mut units, mut doc) = (Vec::new(), Vec::new());
    for shard in shards {
        for command in commands(shard) {
            if command[..BASE.len()] != BASE {
                bail!(
                    "shard {}'s command `cargo {}` does not start with `cargo {}`: it would not \
                     build as `cargo test --all --release` does",
                    shard.number,
                    command.join(" "),
                    BASE.join(" ")
                );
            }
            let mut args = command[BASE.len()..].iter();
            while let Some(arg) = args.next() {
                match arg.as_str() {
                    "--test" => {
                        let name = args.next().context("--test without a name")?;
                        seen.entry(name.clone()).or_default().push(shard.number);
                    }
                    "--lib" => units.push(shard.number),
                    "--bins" => {}
                    "--doc" => doc.push(shard.number),
                    other => bail!("shard {}: unexpected argument {other}", shard.number),
                }
            }
        }
    }
    let missing: Vec<&String> = names.keys().filter(|n| !seen.contains_key(*n)).collect();
    if !missing.is_empty() {
        bail!(
            "these test targets are in no release shard, so no release-profile run tests them: {}",
            join(&missing)
        );
    }
    let twice: Vec<String> = seen
        .iter()
        .filter(|(_, at)| at.len() > 1)
        .map(|(n, at)| format!("{n} (shards {at:?})"))
        .collect();
    if !twice.is_empty() {
        bail!(
            "these test targets are in more than one shard: {}",
            twice.join(", ")
        );
    }
    let unknown: Vec<&String> = seen.keys().filter(|n| !names.contains_key(*n)).collect();
    if !unknown.is_empty() {
        bail!(
            "the shards name test targets no package has: {}",
            join(&unknown)
        );
    }
    if has_units && units.len() != 1 {
        bail!(
            "the libraries' and binaries' own tests (--lib --bins) must run in exactly one shard, \
             not in {units:?}"
        );
    }
    if has_doc && doc.len() != 1 {
        bail!("the doctests (--doc) must run in exactly one shard, not in {doc:?}");
    }
    let binaries: Vec<usize> = shards.iter().map(|s| s.binaries).collect();
    Ok(format!(
        "{} shards run {} test targets ({} binaries with the units: {binaries:?}), the units \
         and the doctests",
        shards.len(),
        names.len(),
        binaries.iter().sum::<usize>()
    ))
}

fn join(items: &[&String]) -> String {
    items
        .iter()
        .map(|s| s.as_str())
        .collect::<Vec<_>>()
        .join(", ")
}

/// Proves that `ci.yml` (its text) runs exactly [`SHARDS`] shards of [`JOB`] with [`STEP_RUN`],
/// without stopping the others when one fails, and runs no other release-profile test.
pub fn check_workflow(ci: &str) -> Result<()> {
    let wf: serde_yaml::Value = serde_yaml::from_str(ci).context("reading ci.yml")?;
    let jobs = wf["jobs"].as_mapping().context("ci.yml has no jobs")?;
    let job = &wf["jobs"][JOB];
    if job.is_null() {
        bail!("ci.yml has no job {JOB}");
    }
    let want: Vec<u64> = (1..=SHARDS as u64).collect();
    let matrix: Option<Vec<u64>> = job["strategy"]["matrix"]["shard"]
        .as_sequence()
        .map(|seq| seq.iter().filter_map(|v| v.as_u64()).collect());
    if matrix.as_ref() != Some(&want) {
        bail!(
            "{JOB}'s matrix runs the shards {matrix:?}, not 1 to {SHARDS}: a shard the matrix \
             leaves out runs in no job"
        );
    }
    if job["strategy"]["fail-fast"].as_bool() != Some(false) {
        bail!(
            "{JOB} must say `fail-fast: false`: with GitHub's default one red shard cancels the \
             others and their tests go unmeasured"
        );
    }
    let runs_shard = job["steps"]
        .as_sequence()
        .into_iter()
        .flatten()
        .any(|s| s["run"].as_str().is_some_and(|r| r.trim() == STEP_RUN));
    if !runs_shard {
        bail!("{JOB} has no step that runs `{STEP_RUN}`");
    }
    for (id, other) in jobs {
        let id = id.as_str().unwrap_or_default();
        for step in other["steps"].as_sequence().into_iter().flatten() {
            let run = step["run"].as_str().unwrap_or_default();
            let release_test = run.lines().any(|l| {
                let l = l.trim();
                l.starts_with("cargo test") && l.split_whitespace().any(|a| a == "--release")
            });
            if release_test {
                bail!(
                    "{id} runs a release-profile `cargo test` of its own; the release tests run \
                     in {JOB}'s shards"
                );
            }
        }
    }
    Ok(())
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

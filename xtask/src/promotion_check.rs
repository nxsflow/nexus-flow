//! `cargo xtask promotion-check X.Y.Z [--now <time>] [--remote <name>]` (NXS-360): the promotion
//! conditions of a stable, as NoCentralDB's `scripts/release/promotion-check.mjs` reports them, as
//! a Markdown table pm pastes into the proposal to the owner. It first fetches `<remote>` with its
//! tags, then reads the release branch as `<remote>/release/X.Y`. Published facts come from GitHub
//! releases, never from a tag's existence or date. The conditions:
//!
//! 1. **Soak.** The latest beta is the highest `vX.Y.Z-beta.N` tag, by number. Its GitHub release
//!    (`gh release view <tag> --json publishedAt`) was published at least 7 days before now. FAIL
//!    when it is younger, when there is no beta tag, when gh has no release for it or it is a
//!    draft, or when gh is missing.
//! 2. **No open regression.** MANUAL, on the tracker.
//! 3. **Same product code.** Every path that differs between the latest beta and the branch head
//!    is under `release-notes/` or `changes/`; FAIL names the others.
//! 4. **Audit.** `cargo deny check advisories`, with the repository's `deny.toml`, in a temporary
//!    worktree of the branch head, exits 0. A missing tool is a FAIL, never a pass.
//! 5. **Notes approved.** MANUAL (the owner approves the notes), with a mechanical part: every
//!    breaking fragment at the branch head names a ticket that `release-notes/X.Y.Z.md` there
//!    mentions as a whole id; when `changes/` holds no fragment any more, pm checked it.
//!
//! A mechanical condition (1, 3, 4, the mechanical part of 5) that fails makes the command fail;
//! the table is printed either way.

use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};

use crate::fragments::{self, Kind};
use crate::next_version::git;
use crate::release_version::Version;
use crate::verify_tag::{betas_of, fragments_at};

const SOAK_DAYS: i64 = 7;
const PASS: &str = "PASS";
const FAIL: &str = "FAIL";
const MANUAL: &str = "MANUAL";

/// What [`check`] reads.
#[derive(Clone, Debug)]
pub struct Opts {
    /// The version, `X.Y.Z`.
    pub version: String,
    /// Now, as `YYYY-MM-DDTHH:MM:SSZ`.
    pub now: String,
    /// The remote to fetch and read the release branch from.
    pub remote: String,
    /// The gh command.
    pub gh: String,
    /// The audit command, run without arguments in the worktree; `None` is
    /// `cargo deny check advisories`.
    pub audit: Option<String>,
    /// The seams in effect (an environment override, `--now`), named in the header.
    pub overrides: Vec<String>,
}

/// The report.
#[derive(Clone, Debug)]
pub struct Report {
    /// What was read: the branch and its head, the latest beta, now.
    pub header: String,
    /// The Markdown table.
    pub table: String,
    /// The mechanical conditions that failed, by number.
    pub failed: Vec<u8>,
}

struct Ctx<'a> {
    opts: &'a Opts,
    version: Version,
    branch: String,
    head: Option<String>,
    beta: Option<String>,
    now: i64,
}

type Row = (&'static str, String);

/// Fetch `opts.remote` and report the conditions of `opts.version`.
pub fn check(root: &Path, opts: &Opts) -> Result<Report> {
    let version = Version::parse(&opts.version)
        .ok()
        .filter(|v| *v == v.plain())
        .with_context(|| format!("{:?} is not X.Y.Z", opts.version))?;
    let now = unix_seconds(&opts.now)
        .with_context(|| format!("now {:?} is not YYYY-MM-DDTHH:MM:SSZ", opts.now))?;
    git(root, &["fetch", "--quiet", "--tags", &opts.remote])
        .context("fetching the remote; nothing was checked")?;
    let branch = format!(
        "{}/release/{}.{}",
        opts.remote, version.major, version.minor
    );
    let head = git(
        root,
        &[
            "rev-parse",
            "--verify",
            "--quiet",
            &format!("{branch}^{{commit}}"),
        ],
    )
    .ok()
    .map(|s| s.trim().to_owned());
    let beta = betas_of(root, &version)?.first().map(|b| format!("v{b}"));
    let ctx = Ctx {
        opts,
        version,
        branch,
        head,
        beta,
        now,
    };
    let guarded = |row: fn(&Path, &Ctx) -> Result<Row>| {
        row(root, &ctx).unwrap_or_else(|e| (FAIL, format!("{e:#}")))
    };
    let regression = (
        MANUAL,
        format!(
            "on the tracker (Linear, team NXS): no open bug found in a beta of {}, and no P0 or \
             P1 bug whose fix would say introduced: cycle",
            ctx.version
        ),
    );
    let rows: [(u8, &str, Row, bool); 5] = [
        (1, "Soak", guarded(soak), true),
        (2, "No open regression", regression, false),
        (3, "Same product code", guarded(same_code), true),
        (4, "Audit", guarded(audit), true),
        (5, "Notes approved", guarded(notes), true),
    ];

    let at = match &ctx.head {
        Some(h) => format!("{} at {}", ctx.branch, &h[..12]),
        None => format!("{} (missing)", ctx.branch),
    };
    let mut header = format!(
        "promotion-check {}: {at}, latest beta {}, now {}",
        ctx.version,
        ctx.beta.as_deref().unwrap_or("none"),
        opts.now
    );
    if !opts.overrides.is_empty() {
        header.push_str(&format!(
            "\noverrides in effect: {}; this table is not evidence for a release",
            opts.overrides.join(", ")
        ));
    }
    let mut table = vec![
        "| # | Condition | Result | Evidence |".to_owned(),
        "| --- | --- | --- | --- |".to_owned(),
    ];
    let mut failed = Vec::new();
    for (n, name, (result, evidence), mechanical) in rows {
        table.push(format!("| {n} | {name} | {result} | {} |", cell(&evidence)));
        if mechanical && result == FAIL {
            failed.push(n);
        }
    }
    Ok(Report {
        header,
        table: table.join("\n"),
        failed,
    })
}

/// 1. Soak.
fn soak(root: &Path, ctx: &Ctx) -> Result<Row> {
    let Some(beta) = &ctx.beta else {
        return Ok((FAIL, format!("no beta tag v{}-beta.N", ctx.version)));
    };
    let out = match Command::new(&ctx.opts.gh)
        .current_dir(root)
        .args(["release", "view", beta, "--json", "publishedAt"])
        .output()
    {
        Ok(out) => out,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            return Ok((FAIL, "gh is not installed (https://cli.github.com)".into()))
        }
        Err(e) => return Err(e).context("running gh"),
    };
    if !out.status.success() {
        let said = last_lines(&String::from_utf8_lossy(&out.stderr), 1);
        let said = if said.is_empty() {
            last_lines(&String::from_utf8_lossy(&out.stdout), 1)
        } else {
            said
        };
        return Ok((FAIL, format!("no GitHub release for {beta} (gh: {said})")));
    }
    let doc: serde_json::Value = serde_json::from_slice(&out.stdout)
        .with_context(|| format!("gh release view {beta} printed no JSON"))?;
    let Some(published) = doc["publishedAt"].as_str().filter(|s| !s.is_empty()) else {
        return Ok((
            FAIL,
            format!("the GitHub release for {beta} is not published (draft)"),
        ));
    };
    let at =
        unix_seconds(published).with_context(|| format!("gh gave publishedAt {published:?}"))?;
    let age = ctx.now - at;
    let days = |s: i64| format!("{}d {}h", s / 86_400, (s % 86_400) / 3_600);
    Ok(if age >= SOAK_DAYS * 86_400 {
        (
            PASS,
            format!("{beta} published {published}, {} ago", days(age)),
        )
    } else {
        (
            FAIL,
            format!(
                "{beta} published {published}, only {} ago ({SOAK_DAYS}d needed)",
                days(age.max(0))
            ),
        )
    })
}

/// 3. Same product code.
fn same_code(root: &Path, ctx: &Ctx) -> Result<Row> {
    let Some(head) = &ctx.head else {
        return Ok((FAIL, format!("{} does not exist", ctx.branch)));
    };
    let Some(beta) = &ctx.beta else {
        return Ok((FAIL, format!("no beta tag v{}-beta.N", ctx.version)));
    };
    let changed = git(
        root,
        &["diff", "-z", "--no-renames", "--name-only", beta, head],
    )?;
    let paths: Vec<&str> = changed.split('\0').filter(|p| !p.is_empty()).collect();
    let product: Vec<&str> = paths
        .iter()
        .copied()
        .filter(|p| !p.starts_with("release-notes/") && !p.starts_with("changes/"))
        .collect();
    Ok(if product.is_empty() {
        (
            PASS,
            format!(
                "since {beta}, only release-notes/ and changes/ changed on {} ({} path{})",
                ctx.branch,
                paths.len(),
                if paths.len() == 1 { "" } else { "s" }
            ),
        )
    } else {
        (
            FAIL,
            format!(
                "changed on {} since {beta} outside release-notes/ and changes/: {}",
                ctx.branch,
                product.join(", ")
            ),
        )
    })
}

/// 4. Audit, in a temporary worktree of the branch head.
fn audit(root: &Path, ctx: &Ctx) -> Result<Row> {
    let Some(head) = &ctx.head else {
        return Ok((FAIL, format!("{} does not exist", ctx.branch)));
    };
    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let dir = std::env::temp_dir().join(format!("promotion-check-{}-{nanos}", std::process::id()));
    let dir_arg = dir.to_str().context("the temporary path is not UTF-8")?;
    git(root, &["worktree", "add", "-q", "--detach", dir_arg, head])?;
    let (name, mut command) = match &ctx.opts.audit {
        Some(cmd) => (format!("{cmd} (override)"), Command::new(cmd)),
        None => {
            let mut c = Command::new("cargo");
            c.args(["deny", "check", "advisories"]);
            ("cargo deny check advisories".to_owned(), c)
        }
    };
    let ran = command.current_dir(&dir).output();
    let _ = git(root, &["worktree", "remove", "--force", dir_arg]);
    let _ = std::fs::remove_dir_all(&dir);
    let short = &head[..12];
    Ok(match ran {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => (
            FAIL,
            format!("{name} is not installed (cargo install --locked cargo-deny)"),
        ),
        Err(e) => (FAIL, format!("{name} did not run: {e}")),
        Ok(out) if !out.status.success() => {
            let text = format!(
                "{}\n{}",
                String::from_utf8_lossy(&out.stdout),
                String::from_utf8_lossy(&out.stderr)
            );
            if text.contains("no such command") {
                (
                    FAIL,
                    "cargo-deny is not installed (cargo install --locked cargo-deny)".to_owned(),
                )
            } else {
                (
                    FAIL,
                    format!(
                        "{name} exited {} at {short}: {}",
                        out.status.code().unwrap_or(-1),
                        last_lines(&text, 3)
                    ),
                )
            }
        }
        Ok(_) => (
            PASS,
            format!("{name}: clean at {short}; open security advisories are checked by hand"),
        ),
    })
}

/// 5. Notes approved: the mechanical part.
fn notes(root: &Path, ctx: &Ctx) -> Result<Row> {
    let Some(head) = &ctx.head else {
        return Ok((FAIL, format!("{} does not exist", ctx.branch)));
    };
    let paths = fragments_at(root, head)?;
    if paths.is_empty() {
        return Ok((
            MANUAL,
            "fragments already removed, checked by pm; the owner approves the notes in the final \
             notes PR"
                .to_owned(),
        ));
    }
    let mut breaking = Vec::new();
    let mut invalid = Vec::new();
    for path in &paths {
        let text = git(root, &["show", &format!("{head}:{path}")])?;
        match fragments::parse(&text) {
            Ok(f) if f.kind == Kind::Breaking => breaking.push((path.clone(), f.tickets)),
            Ok(_) => {}
            Err(e) => invalid.push(format!("{path}: {e:#}")),
        }
    }
    if !invalid.is_empty() {
        return Ok((FAIL, invalid.join("; ")));
    }
    let file = format!("release-notes/{}.md", ctx.version);
    let Ok(text) = git(root, &["show", &format!("{head}:{file}")]) else {
        return Ok((FAIL, format!("{file} does not exist at {}", ctx.branch)));
    };
    let missing: Vec<String> = breaking
        .iter()
        .filter(|(_, tickets)| !tickets.iter().any(|t| mentions(&text, t)))
        .map(|(path, tickets)| {
            format!(
                "{path} (breaking): none of {} is in {file}",
                tickets.join(", ")
            )
        })
        .collect();
    if !missing.is_empty() {
        return Ok((FAIL, missing.join("; ")));
    }
    let named = if breaking.is_empty() {
        "no breaking fragment".to_owned()
    } else {
        format!(
            "every breaking fragment has a ticket in {file}: {}",
            breaking
                .iter()
                .map(|(p, _)| p.as_str())
                .collect::<Vec<_>>()
                .join(", ")
        )
    };
    Ok((
        MANUAL,
        format!(
            "{named}; the owner approves the notes, each breaking change with its migration, in \
             the notes PR"
        ),
    ))
}

/// Whether `text` names `ticket` as a whole id: `NXS-1` is not in `NXS-10` or `XNXS-1`, and a
/// full stop after it ends a sentence.
fn mentions(text: &str, ticket: &str) -> bool {
    let word = |c: char| c.is_alphanumeric() || c == '_';
    text.match_indices(ticket).any(|(at, _)| {
        let before = text[..at].chars().next_back();
        let rest = &text[at + ticket.len()..];
        let mut after = rest.chars();
        let next = after.next();
        let ok_before = !before.is_some_and(|c| word(c) || c == '.' || c == '-');
        let ok_after = match next {
            None => true,
            Some('.') => !after.next().is_some_and(word),
            Some(c) => !word(c),
        };
        ok_before && ok_after
    })
}

fn last_lines(text: &str, n: usize) -> String {
    let lines: Vec<&str> = text.lines().filter(|l| !l.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(n)..].join("<br>")
}

fn cell(text: &str) -> String {
    text.replace('|', "\\|").replace('\n', "<br>")
}

/// Seconds since the Unix epoch of `YYYY-MM-DDTHH:MM:SSZ` (UTC), or `None`.
pub fn unix_seconds(s: &str) -> Option<i64> {
    let b = s.as_bytes();
    if b.len() != 20 || b[4] != b'-' || b[7] != b'-' || b[10] != b'T' || b[13] != b':' {
        return None;
    }
    if b[16] != b':' || b[19] != b'Z' {
        return None;
    }
    let num = |r: std::ops::Range<usize>| -> Option<i64> {
        let part = s.get(r)?;
        part.bytes()
            .all(|c| c.is_ascii_digit())
            .then(|| part.parse().ok())?
    };
    let (y, m, d) = (num(0..4)?, num(5..7)?, num(8..10)?);
    let (hh, mm, ss) = (num(11..13)?, num(14..16)?, num(17..19)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) || hh > 23 || mm > 59 || ss > 60 {
        return None;
    }
    // Days from civil (Howard Hinnant's algorithm).
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = (m + 9) % 12;
    let doy = (153 * mp + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;
    Some(days * 86_400 + hh * 3_600 + mm * 60 + ss)
}

/// The current time as `YYYY-MM-DDTHH:MM:SSZ`.
pub fn now_utc() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or_default();
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Civil from days (Howard Hinnant's algorithm).
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        rem / 3_600,
        (rem % 3_600) / 60,
        rem % 60
    )
}

/// Run the check and print it; fail when a mechanical condition failed.
pub fn run(root: &Path, opts: &Opts) -> Result<()> {
    let report = check(root, opts)?;
    println!("{}\n\n{}", report.header, report.table);
    if !report.failed.is_empty() {
        let n: Vec<String> = report.failed.iter().map(u8::to_string).collect();
        bail!(
            "{} mechanical condition{} failed: {}",
            n.len(),
            if n.len() == 1 { "" } else { "s" },
            n.join(", ")
        );
    }
    Ok(())
}

#[cfg(test)]
#[path = "promotion_check_tests.rs"]
mod tests;

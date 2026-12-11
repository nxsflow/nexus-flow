//! `cargo xtask deps …` (nexus-flow-6j6v.2dn0): the two halves of the dependency vulnerability
//! gate that no off-the-shelf tool carries — see docs/runbooks/dependency-vulnerabilities.md.
//!
//! `cargo deny check` refuses an advisory against a shipped Rust crate, and an advisory that is
//! accepted for now is an `[advisories] ignore` entry in `deny.toml`. cargo-deny takes exactly two
//! keys there, `id` and `reason`, so it has no notion of an exception running OUT: an ignore entry
//! written today silences that advisory for good. `deps exceptions` is the missing half. Every
//! entry must carry its expiry at the head of its reason and name its board item, a Linear ticket
//! id (`NEX-214`) or a v1 board id (`6j6v.xxxx`) —
//!
//! ```toml
//! { id = "RUSTSEC-2024-0449", reason = "expires 2027-01-31: <why it is accepted> (6j6v.xxxx)" }
//! ```
//!
//! — and the gate turns red on the day the date passes, without anybody touching the tree. That
//! is why the check runs on the daily schedule too, and not only on a change.
//!
//! `npm audit` has no ignore list at all, so `deps npm-audit <dir>` runs it for one npm package
//! (production dependencies only: `--omit=dev`) and subtracts the exceptions recorded in
//! `<dir>/npm-audit.toml`, which take the same `{ id, reason }` shape and obey the same rule. A
//! package that declares no runtime dependency passes without a lockfile; one that declares any
//! and has no lockfile fails, because there would be nothing to audit.

use std::path::Path;
use std::process::Command;

use anyhow::{bail, Context, Result};

/// One recorded exception: the advisory it accepts and the reason it is accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Exception {
    pub id: String,
    pub reason: String,
}

/// One advisory `npm audit` reports against an installed package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NpmFinding {
    pub package: String,
    pub severity: String,
    /// The GHSA id, taken from the advisory URL.
    pub advisory: String,
    pub title: String,
}

/// Read the exceptions stored at `path` (`["advisories", "ignore"]` in deny.toml, `["ignore"]` in
/// an npm-audit.toml). A missing key is no exceptions. An entry that is a bare id string — the
/// shape cargo-deny also accepts — comes back with an empty reason, so [`problems`] refuses it.
pub fn parse_exceptions(text: &str, path: &[&str]) -> Result<Vec<Exception>> {
    let doc: toml_edit::DocumentMut = text.parse().context("not valid TOML")?;
    let mut item = doc.as_item();
    for key in path {
        match item.get(key) {
            Some(next) => item = next,
            None => return Ok(Vec::new()),
        }
    }
    let at = path.join(".");
    let Some(entries) = item.as_array() else {
        bail!("`{at}` is not an array");
    };
    entries
        .iter()
        .map(|entry| {
            if let Some(id) = entry.as_str() {
                return Ok(Exception {
                    id: id.to_owned(),
                    reason: String::new(),
                });
            }
            let table = entry
                .as_inline_table()
                .with_context(|| format!("an entry of `{at}` is neither an id nor a table"))?;
            let id = table
                .get("id")
                .and_then(|v| v.as_str())
                .with_context(|| format!("an entry of `{at}` has no `id`"))?;
            let reason = table.get("reason").and_then(|v| v.as_str()).unwrap_or("");
            Ok(Exception {
                id: id.to_owned(),
                reason: reason.to_owned(),
            })
        })
        .collect()
}

/// Everything wrong with a list of exceptions on `today` (`YYYY-MM-DD`). Empty means valid.
pub fn problems(exceptions: &[Exception], today: &str) -> Vec<String> {
    let mut out = Vec::new();
    for e in exceptions {
        let Some(expires) = expiry(&e.reason) else {
            out.push(format!(
                "{}: the reason must start with `expires YYYY-MM-DD:` — got {:?}",
                e.id, e.reason
            ));
            continue;
        };
        if expires < today {
            out.push(format!(
                "{}: the exception expired on {expires} — fix the advisory or decide again and \
                 record a new date",
                e.id
            ));
        }
        if !names_a_board_item(&e.reason) {
            out.push(format!(
                "{}: the reason names no board item (`NEX-214` or `<prefix>.<suffix>`, e.g. \
                 6j6v.2dn0) that carries the decision",
                e.id
            ));
        }
    }
    out
}

/// The `YYYY-MM-DD` of a reason that starts `expires YYYY-MM-DD:`, if it is a calendar date.
fn expiry(reason: &str) -> Option<&str> {
    let date = reason.strip_prefix("expires ")?.get(..10)?;
    if reason.get(18..19) != Some(":") {
        return None;
    }
    let b = date.as_bytes();
    let digits = |r: std::ops::Range<usize>| b[r].iter().all(u8::is_ascii_digit);
    if !(digits(0..4) && b[4] == b'-' && digits(5..7) && b[7] == b'-' && digits(8..10)) {
        return None;
    }
    let month: u32 = date[5..7].parse().ok()?;
    let day: u32 = date[8..10].parse().ok()?;
    let year: u32 = date[..4].parse().ok()?;
    let leap = year.is_multiple_of(4) && (!year.is_multiple_of(100) || year.is_multiple_of(400));
    let days_in_month = match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if leap => 29,
        2 => 28,
        _ => return None,
    };
    (1..=days_in_month).contains(&day).then_some(date)
}

/// Whether `text` holds a board id, standing alone: either v1's board id, four lowercase
/// alphanumerics, a dot and four more (`6j6v.2dn0`), or a Linear ticket id, uppercase letters, a
/// dash and digits (`NEX-214`), which is where v2's tickets live until they move into v2
/// (RFC 0002). This restates both id shapes; if either changes, this matcher and its tests change
/// with it.
fn names_a_board_item(text: &str) -> bool {
    names_a_v1_board_id(text) || names_a_linear_ticket_id(text)
}

/// `<prefix>.<suffix>`, both four lowercase alphanumerics, standing alone.
fn names_a_v1_board_id(text: &str) -> bool {
    let b = text.as_bytes();
    let id_char = |c: u8| c.is_ascii_digit() || c.is_ascii_lowercase();
    (4..b.len().saturating_sub(4)).any(|dot| {
        b[dot] == b'.'
            && b[dot - 4..dot].iter().all(|&c| id_char(c))
            && b[dot + 1..dot + 5].iter().all(|&c| id_char(c))
            && (dot == 4 || !b[dot - 5].is_ascii_alphanumeric())
            && b.get(dot + 5).is_none_or(|c| !c.is_ascii_alphanumeric())
    })
}

/// `<UPPER>-<digits>`, at least one of each, standing alone. A dash on either side does not
/// count as standing alone, so an advisory id such as `RUSTSEC-2024-0449` or `CVE-2024-1234` is
/// not taken for a ticket.
fn names_a_linear_ticket_id(text: &str) -> bool {
    let b = text.as_bytes();
    (1..b.len()).any(|dash| {
        if b[dash] != b'-' {
            return false;
        }
        let team = b[..dash]
            .iter()
            .rev()
            .take_while(|c| c.is_ascii_uppercase())
            .count();
        let number = b[dash + 1..]
            .iter()
            .take_while(|c| c.is_ascii_digit())
            .count();
        team > 0
            && number > 0
            && (dash - team)
                .checked_sub(1)
                .and_then(|before| b.get(before))
                .is_none_or(|&c| !c.is_ascii_alphanumeric() && c != b'-')
            && b.get(dash + 1 + number)
                .is_none_or(|&c| !c.is_ascii_alphanumeric() && c != b'-')
    })
}

/// The advisories in an `npm audit --json` report. A report that carries an `error` (the
/// registry could not be asked) is an error here too: an audit that did not run proves nothing.
pub fn npm_findings(audit_json: &str) -> Result<Vec<NpmFinding>> {
    let report: serde_json::Value =
        serde_json::from_str(audit_json).context("npm audit did not print JSON")?;
    if let Some(error) = report.get("error") {
        bail!("npm audit could not run: {error}");
    }
    let vulnerabilities = report
        .get("vulnerabilities")
        .and_then(|v| v.as_object())
        .context("npm audit's report has no `vulnerabilities` object")?;
    let mut out = Vec::new();
    for (package, entry) in vulnerabilities {
        // A `via` that is a plain string only points at another package of the report; the
        // advisory itself is the object form, listed under the package it is filed against.
        for via in entry["via"].as_array().into_iter().flatten() {
            let Some(url) = via.get("url").and_then(|u| u.as_str()) else {
                continue;
            };
            out.push(NpmFinding {
                package: package.clone(),
                severity: via["severity"].as_str().unwrap_or("unknown").to_owned(),
                advisory: url.rsplit('/').next().unwrap_or(url).to_owned(),
                title: via["title"].as_str().unwrap_or("").to_owned(),
            });
        }
    }
    Ok(out)
}

/// The findings no exception covers, and the exceptions no finding needs any more.
pub fn npm_verdict(
    findings: &[NpmFinding],
    exceptions: &[Exception],
) -> (Vec<NpmFinding>, Vec<String>) {
    let open = findings
        .iter()
        .filter(|f| !exceptions.iter().any(|e| e.id == f.advisory))
        .cloned()
        .collect();
    let stale = exceptions
        .iter()
        .filter(|e| !findings.iter().any(|f| f.advisory == e.id))
        .map(|e| e.id.clone())
        .collect();
    (open, stale)
}

/// Whether a package.json declares anything that is installed alongside the package at run time.
pub fn has_runtime_dependencies(package_json: &str) -> Result<bool> {
    let manifest: serde_json::Value =
        serde_json::from_str(package_json).context("package.json is not JSON")?;
    Ok(["dependencies", "optionalDependencies"].iter().any(|key| {
        manifest
            .get(key)
            .and_then(|v| v.as_object())
            .is_some_and(|deps| !deps.is_empty())
    }))
}

/// `cargo xtask deps exceptions`: the ignore entries of `deny.toml`. Returns how many there are.
pub fn check_exceptions(root: &Path) -> Result<usize> {
    check_exceptions_at(root, &system_today())
}

/// [`check_exceptions`] on a given `today` (`YYYY-MM-DD`).
pub fn check_exceptions_at(root: &Path, today: &str) -> Result<usize> {
    let path = root.join("deny.toml");
    let text = std::fs::read_to_string(&path)
        .with_context(|| format!("cannot read {}", path.display()))?;
    let exceptions = parse_exceptions(&text, &["advisories", "ignore"])
        .with_context(|| format!("in {}", path.display()))?;
    refuse_problems(&path, &exceptions, today)?;
    refuse_narrowed_scopes(&path, &text)?;
    Ok(exceptions.len())
}

/// The `[advisories]` keys whose cargo-deny default reaches only the workspace's direct
/// dependencies (`unsound` since 0.19, `unmaintained` since 0.22.0). The gate refuses an advisory
/// against any shipped crate, so deny.toml must set each to `all` itself.
const ADVISORY_SCOPES: [&str; 2] = ["unmaintained", "unsound"];

fn refuse_narrowed_scopes(path: &Path, text: &str) -> Result<()> {
    let doc: toml_edit::DocumentMut = text.parse().context("not valid TOML")?;
    let narrowed: Vec<String> = ADVISORY_SCOPES
        .iter()
        .filter(|key| {
            doc.get("advisories")
                .and_then(|a| a.get(key))
                .and_then(|v| v.as_str())
                != Some("all")
        })
        .map(|key| format!("`{key} = \"all\"`"))
        .collect();
    if narrowed.is_empty() {
        return Ok(());
    }
    bail!(
        "{}: [advisories] must set {}; cargo-deny's default checks only the workspace's direct \
         dependencies (docs/runbooks/dependency-vulnerabilities.md)",
        path.display(),
        narrowed.join(" and ")
    )
}

/// `cargo xtask deps npm-audit <dir>`: the production dependencies of one npm package.
pub fn npm_audit(dir: &Path) -> Result<String> {
    npm_audit_with(dir, &system_today(), run_npm_audit)
}

/// `npm audit --omit=dev --json` in `dir`, returning the report's text. npm exits non-zero
/// whenever it finds anything, so its status says nothing here; the report decides, and a report
/// that is not one fails in [`npm_findings`].
fn run_npm_audit(dir: &Path) -> Result<String> {
    let out = Command::new("npm")
        .args(["audit", "--omit=dev", "--json"])
        .current_dir(dir)
        .output()
        .context("cannot run npm")?;
    Ok(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// [`npm_audit`] on a given `today`, with `run` standing in for [`run_npm_audit`]. Everything
/// that can fail closed without npm — no lockfile, an invalid exception — fails before `run`.
pub fn npm_audit_with(
    dir: &Path,
    today: &str,
    run: impl FnOnce(&Path) -> Result<String>,
) -> Result<String> {
    let manifest = dir.join("package.json");
    let text = std::fs::read_to_string(&manifest)
        .with_context(|| format!("cannot read {}", manifest.display()))?;
    if !has_runtime_dependencies(&text)? {
        return Ok(format!("{}: no runtime dependencies", dir.display()));
    }
    if !dir.join("package-lock.json").is_file() {
        bail!(
            "{}: declares runtime dependencies but has no package-lock.json — there is nothing \
             to audit",
            dir.display()
        );
    }
    let exceptions_path = dir.join("npm-audit.toml");
    let exceptions = if exceptions_path.is_file() {
        let text = std::fs::read_to_string(&exceptions_path)?;
        let list = parse_exceptions(&text, &["ignore"])
            .with_context(|| format!("in {}", exceptions_path.display()))?;
        refuse_problems(&exceptions_path, &list, today)?;
        list
    } else {
        Vec::new()
    };
    let report = run(dir).with_context(|| format!("{}: npm audit", dir.display()))?;
    let findings =
        npm_findings(&report).with_context(|| format!("{}: npm audit", dir.display()))?;
    let (open, stale) = npm_verdict(&findings, &exceptions);
    // A stale exception warns and never fails: the advisory it covered is gone, which is the
    // outcome the process wants. It is named, so the next change removes it.
    let warnings: Vec<String> = stale
        .iter()
        .map(|id| {
            format!(
                "warning: {}: exception {id} matches no advisory any more — remove it",
                exceptions_path.display()
            )
        })
        .collect();
    for w in &warnings {
        eprintln!("{w}");
    }
    if !open.is_empty() {
        let lines: Vec<String> = open
            .iter()
            .map(|f| {
                format!(
                    "  {} {} {} — {}",
                    f.severity, f.package, f.advisory, f.title
                )
            })
            .collect();
        bail!(
            "{}: {} advisory(ies) against production dependencies — fix them, or record each \
             in {} (docs/runbooks/dependency-vulnerabilities.md):\n{}",
            dir.display(),
            open.len(),
            exceptions_path.display(),
            lines.join("\n")
        );
    }
    let mut summary = format!(
        "{}: npm audit clean ({} finding(s) covered by a recorded exception)",
        dir.display(),
        findings.len()
    );
    for w in warnings {
        summary.push('\n');
        summary.push_str(&w);
    }
    Ok(summary)
}

/// The npm packages that ship, and so are audited: none. The agent sidecar left with the run
/// crates (NXS-354), and the `@nexus-flow/mcp` runner shim with the MCP server (NXS-368).
pub const SHIPPED_NPM_PACKAGES: &[&str] = &[];

/// The outcome of every check, in order: `Ok` with each line when all passed, `Err` naming every
/// check that failed. Every check has run by then — one red never hides the next.
pub fn verdict(results: Vec<(String, Result<String>)>) -> Result<String> {
    let total = results.len();
    let mut passed = Vec::new();
    let mut failed = Vec::new();
    for (check, result) in results {
        match result {
            Ok(line) => passed.push(format!("{check}: {line}")),
            Err(e) => failed.push(format!("{check}: {e:#}")),
        }
    }
    if failed.is_empty() {
        return Ok(passed.join("\n"));
    }
    bail!(
        "{} of {total} dependency check(s) failed (docs/runbooks/dependency-vulnerabilities.md):\n\n{}",
        failed.len(),
        failed.join("\n\n")
    )
}

/// `cargo xtask deps audit`: the whole gate — `cargo deny check`, the exceptions of deny.toml and
/// npm audit for every shipped npm package. The one command both CI and the daily run invoke.
pub fn audit(root: &Path) -> Result<String> {
    let mut results = vec![("cargo deny check".to_owned(), cargo_deny(root))];
    results.push((
        "deny.toml exceptions".to_owned(),
        check_exceptions(root).map(|n| format!("{n} recorded, none expired")),
    ));
    for dir in SHIPPED_NPM_PACKAGES {
        results.push((format!("npm audit {dir}"), npm_audit(&root.join(dir))));
    }
    verdict(results)
}

/// `cargo deny check` over deny.toml. Its own report goes to the log as it runs; the status
/// decides.
fn cargo_deny(root: &Path) -> Result<String> {
    let status = Command::new("cargo")
        .args(["deny", "check"])
        .current_dir(root)
        .status()
        .context("cannot run `cargo deny` — install cargo-deny")?;
    if !status.success() {
        bail!("refused ({status}); its report is above");
    }
    Ok("advisories, bans, licenses and sources ok".to_owned())
}

fn refuse_problems(path: &Path, exceptions: &[Exception], today: &str) -> Result<()> {
    let found = problems(exceptions, today);
    if found.is_empty() {
        return Ok(());
    }
    bail!(
        "{}: {} exception(s) not valid (docs/runbooks/dependency-vulnerabilities.md):\n  {}",
        path.display(),
        found.len(),
        found.join("\n  ")
    )
}

/// Today's date as `YYYY-MM-DD` (UTC) from the system clock, with NO override. For a gate whose
/// verdict depends on the date — `deps exceptions` refuses an expired exception — an environment
/// variable that moves the date would be a switch that silences the gate (6j6v.2dn0).
fn system_today() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days-since-Unix-epoch → civil `(year, month, day)` (Howard Hinnant's algorithm). Keeps
/// date formatting dependency-free and deterministic.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (y + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_audited_npm_package_is_in_the_repository() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        for dir in SHIPPED_NPM_PACKAGES {
            assert!(
                root.join(dir).join("package.json").is_file(),
                "{dir} is audited but holds no package.json"
            );
        }
    }

    fn ex(id: &str, reason: &str) -> Exception {
        Exception {
            id: id.into(),
            reason: reason.into(),
        }
    }

    const VALID: &str = "expires 2027-01-31: no maintained successor yet (6j6v.abcd)";

    #[test]
    fn deny_toml_ignore_entries_are_read_with_their_reasons() {
        let text = r#"
[advisories]
version = 2
ignore = [
    { id = "RUSTSEC-2024-0449", reason = "expires 2027-01-31: why (6j6v.abcd)" },
    "RUSTSEC-2025-0001",
]
"#;
        let got = parse_exceptions(text, &["advisories", "ignore"]).unwrap();
        assert_eq!(
            got,
            vec![
                ex("RUSTSEC-2024-0449", "expires 2027-01-31: why (6j6v.abcd)"),
                ex("RUSTSEC-2025-0001", ""),
            ]
        );
    }

    #[test]
    fn a_file_without_the_key_has_no_exceptions() {
        assert!(
            parse_exceptions("[advisories]\nversion = 2\n", &["advisories", "ignore"])
                .unwrap()
                .is_empty()
        );
    }

    #[test]
    fn an_entry_without_an_id_is_a_parse_error() {
        let text = "ignore = [{ reason = \"expires 2027-01-31: x (6j6v.abcd)\" }]\n";
        assert!(parse_exceptions(text, &["ignore"]).is_err());
    }

    #[test]
    fn a_dated_exception_naming_its_item_is_valid_up_to_and_on_its_expiry_day() {
        let list = [ex("RUSTSEC-2024-0449", VALID)];
        assert!(problems(&list, "2026-10-24").is_empty());
        assert!(problems(&list, "2027-01-31").is_empty());
    }

    #[test]
    fn an_exception_is_refused_the_day_after_it_expires() {
        let got = problems(&[ex("RUSTSEC-2024-0449", VALID)], "2027-02-01");
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(
            got[0].contains("RUSTSEC-2024-0449") && got[0].contains("expired"),
            "{got:?}"
        );
    }

    #[test]
    fn an_exception_without_an_expiry_at_the_head_of_its_reason_is_refused() {
        for reason in [
            "",
            "no maintained successor yet (6j6v.abcd)",
            "no successor, expires 2027-01-31 (6j6v.abcd)",
            "expires 2027-1-31: short month (6j6v.abcd)",
            "expires 2027-13-01: no such month (6j6v.abcd)",
            "expires 2027-01-31 no colon (6j6v.abcd)",
        ] {
            let got = problems(&[ex("RUSTSEC-2024-0449", reason)], "2026-10-24");
            assert_eq!(got.len(), 1, "reason {reason:?} must be refused: {got:?}");
            assert!(got[0].contains("RUSTSEC-2024-0449"), "{got:?}");
        }
    }

    #[test]
    fn an_exception_that_names_no_board_item_is_refused() {
        let got = problems(
            &[ex(
                "RUSTSEC-2024-0449",
                "expires 2027-01-31: accepted for now",
            )],
            "2026-10-24",
        );
        assert_eq!(got.len(), 1, "{got:?}");
        assert!(got[0].contains("board item"), "{got:?}");
    }

    #[test]
    fn a_ticket_id_at_either_end_of_the_text_stands_alone() {
        assert!(names_a_board_item("NEX-214"));
        assert!(names_a_board_item("NEX-214 carries it"));
        assert!(names_a_board_item("carried by NEX-214"));
        assert!(!names_a_board_item("-214"));
    }

    #[test]
    fn a_linear_ticket_id_names_the_board_item_and_a_malformed_one_does_not() {
        for reason in [
            "expires 2027-01-31: accepted for now (NEX-214)",
            "expires 2027-01-31: NEX-214 carries it",
        ] {
            let got = problems(&[ex("RUSTSEC-2024-0449", reason)], "2026-10-24");
            assert!(got.is_empty(), "reason {reason:?} must pass: {got:?}");
        }
        for reason in [
            "expires 2027-01-31: accepted for now (NEX-)",
            "expires 2027-01-31: accepted for now (nex-214)",
            "expires 2027-01-31: accepted for now (xNEX-214)",
            "expires 2027-01-31: accepted for now (NEX-214a)",
            "expires 2027-01-31: same as RUSTSEC-2024-0449",
            "expires 2027-01-31: same as CVE-2024-1234",
        ] {
            let got = problems(&[ex("RUSTSEC-2024-0449", reason)], "2026-10-24");
            assert_eq!(got.len(), 1, "reason {reason:?} must be refused: {got:?}");
            assert!(got[0].contains("board item"), "{got:?}");
        }
    }

    /// Trimmed from a real `npm audit --omit=dev --json` run on v1's agent sidecar before 2dn0 fixed
    /// it: a package with its own advisory, and one whose `via` only points at another package.
    const AUDIT: &str = r#"{
  "auditReportVersion": 2,
  "vulnerabilities": {
    "proxy-addr": {
      "name": "proxy-addr", "severity": "critical", "isDirect": false,
      "via": [{ "source": 1, "name": "proxy-addr", "title": "proxy-addr vulnerable to IP spoofing",
                "url": "https://github.com/advisories/GHSA-jqcg-44mw-7w3h", "severity": "critical" }],
      "range": "1.1.0 - 2.0.7", "nodes": ["node_modules/proxy-addr"], "fixAvailable": true
    },
    "express": {
      "name": "express", "severity": "critical", "isDirect": false, "via": ["proxy-addr"],
      "range": "5.0.0 - 5.2.1", "nodes": ["node_modules/express"], "fixAvailable": true
    }
  },
  "metadata": { "vulnerabilities": { "critical": 2, "total": 2 } }
}"#;

    #[test]
    fn npm_findings_are_the_advisories_not_the_packages_that_merely_pull_them_in() {
        let got = npm_findings(AUDIT).unwrap();
        assert_eq!(
            got,
            vec![NpmFinding {
                package: "proxy-addr".into(),
                severity: "critical".into(),
                advisory: "GHSA-jqcg-44mw-7w3h".into(),
                title: "proxy-addr vulnerable to IP spoofing".into(),
            }]
        );
    }

    #[test]
    fn a_clean_npm_report_has_no_findings() {
        let clean = r#"{"auditReportVersion":2,"vulnerabilities":{},"metadata":{}}"#;
        assert!(npm_findings(clean).unwrap().is_empty());
    }

    #[test]
    fn an_npm_report_that_carries_an_error_fails_closed() {
        let failed = r#"{"error":{"code":"ENOTFOUND","summary":"request failed"}}"#;
        assert!(npm_findings(failed).is_err());
        assert!(npm_findings("not json").is_err());
    }

    #[test]
    fn an_exception_covers_its_advisory_and_an_unneeded_one_is_reported_stale() {
        let findings = npm_findings(AUDIT).unwrap();
        let (open, stale) = npm_verdict(&findings, &[]);
        assert_eq!(open, findings, "without an exception every finding is open");
        assert!(stale.is_empty());

        let (open, stale) = npm_verdict(
            &findings,
            &[
                ex("GHSA-jqcg-44mw-7w3h", VALID),
                ex("GHSA-xxxx-xxxx-xxxx", VALID),
            ],
        );
        assert!(open.is_empty(), "{open:?}");
        assert_eq!(stale, vec!["GHSA-xxxx-xxxx-xxxx".to_string()]);
    }

    #[test]
    fn runtime_dependencies_are_dependencies_or_optional_ones_never_dev() {
        assert!(!has_runtime_dependencies(r#"{"name":"x"}"#).unwrap());
        assert!(
            !has_runtime_dependencies(r#"{"dependencies":{},"devDependencies":{"a":"1"}}"#)
                .unwrap()
        );
        assert!(has_runtime_dependencies(r#"{"dependencies":{"a":"1"}}"#).unwrap());
        assert!(has_runtime_dependencies(r#"{"optionalDependencies":{"a":"1"}}"#).unwrap());
    }

    #[test]
    fn the_verdict_passes_only_when_every_check_passed_and_says_what_each_found() {
        let all_green = verdict(vec![
            ("cargo deny check".into(), Ok("advisories ok".into())),
            ("npm/example".into(), Ok("npm audit clean".into())),
        ])
        .unwrap();
        assert!(
            all_green.contains("cargo deny check: advisories ok"),
            "{all_green}"
        );
        assert!(
            all_green.contains("npm/example: npm audit clean"),
            "{all_green}"
        );
    }

    #[test]
    fn the_verdict_names_every_failed_check_not_only_the_first() {
        let err = verdict(vec![
            (
                "cargo deny check".into(),
                Err(anyhow::anyhow!("advisories FAILED")),
            ),
            ("deny.toml exceptions".into(), Ok("1 recorded".into())),
            ("npm/example".into(), Err(anyhow::anyhow!("2 advisories"))),
        ])
        .unwrap_err()
        .to_string();
        assert!(err.contains("2 of 3"), "{err}");
        assert!(
            err.contains("cargo deny check") && err.contains("advisories FAILED"),
            "{err}"
        );
        assert!(
            err.contains("npm/example") && err.contains("2 advisories"),
            "{err}"
        );
    }
    #[test]
    fn an_impossible_calendar_day_is_refused_and_a_leap_day_is_not() {
        for reason in [
            "expires 2027-02-29: not a leap year (6j6v.abcd)",
            "expires 2027-02-30: no such day (6j6v.abcd)",
            "expires 2027-04-31: april has thirty (6j6v.abcd)",
        ] {
            let got = problems(&[ex("RUSTSEC-2024-0449", reason)], "2026-10-24");
            assert_eq!(got.len(), 1, "{reason:?} must be refused: {got:?}");
        }
        let leap = ex(
            "RUSTSEC-2024-0449",
            "expires 2028-02-29: leap day (6j6v.abcd)",
        );
        assert!(problems(&[leap], "2026-10-24").is_empty());
    }

    /// A package directory with the given package.json, and optionally a lockfile and an
    /// npm-audit.toml.
    fn npm_package(manifest: &str, lockfile: bool, exceptions: Option<&str>) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join("package.json"), manifest).unwrap();
        if lockfile {
            std::fs::write(dir.path().join("package-lock.json"), "{}").unwrap();
        }
        if let Some(text) = exceptions {
            std::fs::write(dir.path().join("npm-audit.toml"), text).unwrap();
        }
        dir
    }

    const WITH_DEPS: &str = r#"{"dependencies":{"proxy-addr":"2"}}"#;

    fn npm_must_not_run(_: &Path) -> Result<String> {
        panic!("npm audit must not run on this path")
    }

    #[test]
    fn a_package_without_runtime_dependencies_passes_without_running_npm() {
        let dir = npm_package(r#"{"devDependencies":{"esbuild":"0.27"}}"#, false, None);
        let got = npm_audit_with(dir.path(), "2026-10-24", npm_must_not_run).unwrap();
        assert!(got.contains("no runtime dependencies"), "{got}");
    }

    #[test]
    fn runtime_dependencies_without_a_lockfile_fail_closed() {
        let dir = npm_package(WITH_DEPS, false, None);
        let err = npm_audit_with(dir.path(), "2026-10-24", npm_must_not_run)
            .unwrap_err()
            .to_string();
        assert!(err.contains("package-lock.json"), "{err}");
    }

    #[test]
    fn an_invalid_npm_exception_fails_before_npm_runs() {
        for text in [
            "ignore = [{ id = \"GHSA-jqcg-44mw-7w3h\", reason = \"expires 2026-10-01: x (6j6v.abcd)\" }]\n",
            "ignore = [{ id = \"GHSA-jqcg-44mw-7w3h\", reason = \"accepted\" }]\n",
        ] {
            let dir = npm_package(WITH_DEPS, true, Some(text));
            let err = npm_audit_with(dir.path(), "2026-10-24", npm_must_not_run)
                .unwrap_err()
                .to_string();
            assert!(err.contains("GHSA-jqcg-44mw-7w3h"), "{err}");
            assert!(err.contains("npm-audit.toml"), "names the file: {err}");
        }
    }

    #[test]
    fn an_uncovered_npm_advisory_fails_and_names_it() {
        let dir = npm_package(WITH_DEPS, true, None);
        let err = npm_audit_with(dir.path(), "2026-10-24", |_| Ok(AUDIT.to_owned()))
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("GHSA-jqcg-44mw-7w3h") && err.contains("critical"),
            "{err}"
        );
    }

    #[test]
    fn an_npm_audit_that_did_not_run_fails_closed() {
        let dir = npm_package(WITH_DEPS, true, None);
        let failed = r#"{"error":{"code":"ENOTFOUND","summary":"request failed"}}"#;
        assert!(npm_audit_with(dir.path(), "2026-10-24", |_| Ok(failed.to_owned())).is_err());
        assert!(npm_audit_with(dir.path(), "2026-10-24", |_| bail!("npm not found")).is_err());
    }

    #[test]
    fn a_covered_advisory_passes_and_a_stale_exception_only_warns() {
        let text = "ignore = [\n\
            { id = \"GHSA-jqcg-44mw-7w3h\", reason = \"expires 2027-01-31: x (6j6v.abcd)\" },\n\
            { id = \"GHSA-xxxx-xxxx-xxxx\", reason = \"expires 2027-01-31: y (6j6v.abcd)\" },\n]\n";
        let dir = npm_package(WITH_DEPS, true, Some(text));
        let got = npm_audit_with(dir.path(), "2026-10-24", |_| Ok(AUDIT.to_owned())).unwrap();
        assert!(got.contains("1 finding(s) covered"), "{got}");
        assert!(
            got.contains("GHSA-xxxx-xxxx-xxxx") && got.contains("matches no advisory"),
            "a stale exception is reported, and does not fail the gate: {got}"
        );
    }

    /// A deny.toml with both scopes at `all` and one ignore entry.
    fn deny_toml(entry: &str) -> tempfile::TempDir {
        deny_toml_with("unmaintained = \"all\"\nunsound = \"all\"\n", entry)
    }

    /// A deny.toml whose `[advisories]` table carries `scopes` and one ignore entry.
    fn deny_toml_with(scopes: &str, entry: &str) -> tempfile::TempDir {
        let dir = tempfile::tempdir().unwrap();
        let text = format!("[advisories]\nversion = 2\n{scopes}ignore = [\n    {entry},\n]\n");
        std::fs::write(dir.path().join("deny.toml"), text).unwrap();
        dir
    }

    const ENTRY: &str =
        r#"{ id = "RUSTSEC-2024-0449", reason = "expires 2027-01-31: x (6j6v.abcd)" }"#;

    #[test]
    fn deny_toml_that_leaves_a_scope_to_cargo_denys_default_is_refused() {
        // cargo-deny 0.22.0 moved the `unmaintained` default from `all` to `workspace`, and 0.19
        // gave `unsound` the same default; either hides an advisory on a transitive crate.
        for scopes in [
            "",
            "unmaintained = \"all\"\n",
            "unsound = \"all\"\n",
            "unmaintained = \"workspace\"\nunsound = \"all\"\n",
            "unmaintained = \"all\"\nunsound = \"transitive\"\n",
        ] {
            let dir = deny_toml_with(scopes, ENTRY);
            let err = check_exceptions_at(dir.path(), "2026-11-29")
                .expect_err(&format!("accepted with {scopes:?}"))
                .to_string();
            assert!(
                err.contains("deny.toml") && err.contains("= \"all\""),
                "{scopes:?}: {err}"
            );
        }
    }

    #[test]
    fn deny_toml_with_both_scopes_at_all_is_accepted() {
        let dir = deny_toml(ENTRY);
        assert_eq!(check_exceptions_at(dir.path(), "2026-11-29").unwrap(), 1);
    }

    #[test]
    fn the_repositorys_deny_toml_sets_both_scopes_to_all() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        check_exceptions_at(root, "2026-11-29").unwrap();
    }

    #[test]
    fn every_workflow_that_installs_cargo_deny_pins_one_exact_version() {
        // An unpinned install takes whatever cargo-deny released last, and a release can change
        // what the gate checks without a change in this repository (it did on 2026-11-24).
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let mut pins = Vec::new();
        for workflow in [
            ".github/workflows/ci.yml",
            ".github/workflows/dependency-audit.yml",
        ] {
            let text = std::fs::read_to_string(root.join(workflow)).unwrap();
            let tools: Vec<&str> = text
                .lines()
                .filter_map(|l| l.trim().strip_prefix("tool: "))
                .filter(|t| t.starts_with("cargo-deny"))
                .collect();
            assert_eq!(tools.len(), 1, "{workflow}: {tools:?}");
            let version = tools[0]
                .strip_prefix("cargo-deny@")
                .unwrap_or_else(|| panic!("{workflow}: `{}` names no version", tools[0]));
            let parts: Vec<&str> = version.split('.').collect();
            assert!(
                parts.len() == 3
                    && parts
                        .iter()
                        .all(|p| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit())),
                "{workflow}: `{version}` is not an exact version"
            );
            pins.push(version.to_owned());
        }
        assert!(
            pins.windows(2).all(|w| w[0] == w[1]),
            "the workflows pin different versions: {pins:?}"
        );
    }

    #[test]
    fn deny_toml_exceptions_pass_while_valid_and_fail_once_expired() {
        let dir = deny_toml(ENTRY);
        assert_eq!(check_exceptions_at(dir.path(), "2027-01-31").unwrap(), 1);
        let err = check_exceptions_at(dir.path(), "2027-02-01")
            .unwrap_err()
            .to_string();
        assert!(
            err.contains("deny.toml") && err.contains("expired"),
            "{err}"
        );
    }

    #[test]
    fn a_bare_id_in_deny_toml_is_refused() {
        let dir = deny_toml(r#""RUSTSEC-2024-0449""#);
        assert!(check_exceptions_at(dir.path(), "2026-10-24").is_err());
    }
}

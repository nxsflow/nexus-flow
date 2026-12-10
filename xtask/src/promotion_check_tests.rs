use super::*;
use crate::release_test_repo::Repo;
use std::os::unix::fs::PermissionsExt;

const NOW: &str = "2026-12-20T12:00:00Z";

/// A repository at 0.700.0 with an origin: `release/0.700` cut with a breaking fragment for
/// NXS-1, `v0.700.0-beta.1` on it, both pushed. Holds the origin and the stubs' directory.
struct Case {
    repo: Repo,
    _origin: tempfile::TempDir,
    stubs: tempfile::TempDir,
}

impl Case {
    fn new() -> Self {
        let repo = Repo::new("0.700.0");
        let origin = repo.origin();
        repo.fragment("a-break", "breaking", "NXS-1");
        repo.write(
            "release-notes/0.700.0.md",
            "# 0.700.0\n\nNXS-1 changes the store.\n",
        );
        repo.commit("the notes PR");
        repo.git(&["switch", "-q", "-c", "release/0.700"]);
        repo.tag("v0.700.0-beta.1");
        repo.git(&["push", "-q", "origin", "main", "release/0.700", "--tags"]);
        Case {
            repo,
            _origin: origin,
            stubs: tempfile::tempdir().unwrap(),
        }
    }

    /// A stub command that prints `out` and exits with `code`.
    fn stub(&self, name: &str, out: &str, code: i32) -> String {
        let path = self.stubs.path().join(name);
        std::fs::write(
            &path,
            format!("#!/bin/sh\ncat <<'EOF'\n{out}\nEOF\nexit {code}\n"),
        )
        .unwrap();
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755)).unwrap();
        path.to_str().unwrap().to_owned()
    }

    /// A push of the release branch to origin, after a commit made by `f`.
    fn on_branch(&self, message: &str, f: impl FnOnce(&Repo)) {
        f(&self.repo);
        self.repo.commit(message);
        self.repo
            .git(&["push", "-q", "origin", "release/0.700", "--tags"]);
    }

    fn opts(&self, published: &str) -> Opts {
        Opts {
            version: "0.700.0".into(),
            now: NOW.into(),
            remote: "origin".into(),
            gh: self.stub("gh", &format!("{{\"publishedAt\":\"{published}\"}}"), 0),
            audit: Some(self.stub("audit", "advisories ok", 0)),
            overrides: vec![],
        }
    }

    fn check(&self, opts: &Opts) -> Report {
        check(self.repo.root(), opts).unwrap()
    }
}

fn row(report: &Report, n: usize) -> (String, String) {
    let line = report
        .table
        .lines()
        .find(|l| l.starts_with(&format!("| {n} |")))
        .unwrap_or_else(|| panic!("no row {n}:\n{}", report.table));
    let cells: Vec<&str> = line.split(" | ").collect();
    (
        cells[2].to_owned(),
        cells[3].trim_end_matches(" |").to_owned(),
    )
}

#[test]
fn a_ripe_release_passes_every_mechanical_condition() {
    let case = Case::new();
    let report = case.check(&case.opts("2026-12-12T12:00:00Z"));
    let t = &report.table;
    assert!(t.contains("| # | Condition | Result | Evidence |"), "{t}");
    let names: Vec<String> = t
        .lines()
        .filter(|l| l.starts_with("| ") && !l.starts_with("| #") && !l.starts_with("| ---"))
        .map(|l| l.split(" | ").nth(1).unwrap().to_owned())
        .collect();
    assert_eq!(
        names,
        [
            "Soak",
            "No open regression",
            "Same product code",
            "Audit",
            "Notes approved"
        ]
    );
    let (soak, evidence) = row(&report, 1);
    assert_eq!(soak, "PASS", "{evidence}");
    assert!(evidence.contains("v0.700.0-beta.1 published 2026-12-12T12:00:00Z, 8d 0h ago"));
    assert_eq!(row(&report, 2).0, "MANUAL");
    assert_eq!(row(&report, 3).0, "PASS", "{t}");
    assert_eq!(row(&report, 4).0, "PASS", "{t}");
    let (notes, evidence) = row(&report, 5);
    assert_eq!(notes, "MANUAL", "{evidence}");
    assert!(evidence.contains("changes/a-break.md"), "{evidence}");
    assert!(report.failed.is_empty(), "{t}");
    assert!(
        report.header.contains("origin/release/0.700 at")
            && report.header.contains("latest beta v0.700.0-beta.1"),
        "{}",
        report.header
    );
}

#[test]
fn c1_the_soak_is_seven_days_of_a_published_beta() {
    let case = Case::new();
    let report = case.check(&case.opts("2026-12-18T12:00:00Z"));
    let (soak, evidence) = row(&report, 1);
    assert_eq!(soak, "FAIL");
    assert!(
        evidence.contains("only 2d 0h ago (7d needed)"),
        "{evidence}"
    );
    assert_eq!(report.failed, [1]);

    let mut opts = case.opts("");
    opts.gh = case.stub("gh-none", "release not found", 1);
    let (soak, evidence) = row(&case.check(&opts), 1);
    assert_eq!(soak, "FAIL");
    assert!(
        evidence.contains("no GitHub release for v0.700.0-beta.1"),
        "{evidence}"
    );

    opts.gh = case.stub("gh-draft", "{\"publishedAt\":null}", 0);
    let (_, evidence) = row(&case.check(&opts), 1);
    assert!(evidence.contains("is not published"), "{evidence}");

    opts.gh = "/no/such/gh".into();
    let (_, evidence) = row(&case.check(&opts), 1);
    assert!(evidence.contains("gh is not installed"), "{evidence}");
}

#[test]
fn c1_without_a_beta_tag_nothing_soaked() {
    let case = Case::new();
    case.repo.git(&["tag", "-d", "v0.700.0-beta.1"]);
    case.repo
        .git(&["push", "-q", "origin", ":refs/tags/v0.700.0-beta.1"]);
    let report = case.check(&case.opts("2026-12-01T00:00:00Z"));
    let (soak, evidence) = row(&report, 1);
    assert_eq!(soak, "FAIL");
    assert!(
        evidence.contains("no beta tag v0.700.0-beta.N"),
        "{evidence}"
    );
    assert_eq!(row(&report, 3).0, "FAIL");
}

#[test]
fn c3_the_product_code_is_the_beta_s() {
    let case = Case::new();
    case.on_branch("notes", |r| {
        r.write("release-notes/0.700.0.md", "# 0.700.0\n\nNXS-1, curated.\n")
    });
    assert_eq!(
        row(&case.check(&case.opts("2026-12-01T00:00:00Z")), 3).0,
        "PASS"
    );
    case.on_branch("a product change", |r| {
        r.write("crates/a/src/lib.rs", "// changed\n")
    });
    let report = case.check(&case.opts("2026-12-01T00:00:00Z"));
    let (same, evidence) = row(&report, 3);
    assert_eq!(same, "FAIL");
    assert!(
        evidence.contains(
            "since v0.700.0-beta.1 outside release-notes/ and changes/: crates/a/src/lib.rs"
        ),
        "{evidence}"
    );
    assert_eq!(report.failed, [3]);
}

#[test]
fn c4_the_audit_runs_on_the_branch_head() {
    let case = Case::new();
    let mut opts = case.opts("2026-12-01T00:00:00Z");
    opts.audit = Some(case.stub("audit-red", "error[vulnerability]: RUSTSEC-2026-0001", 1));
    let report = case.check(&opts);
    let (audit, evidence) = row(&report, 4);
    assert_eq!(audit, "FAIL");
    assert!(evidence.contains("RUSTSEC-2026-0001"), "{evidence}");
    assert_eq!(report.failed, [4]);
    opts.audit = Some("/no/such/audit".into());
    let (_, evidence) = row(&case.check(&opts), 4);
    assert!(evidence.contains("is not installed"), "{evidence}");
}

#[test]
fn c5_every_breaking_change_is_in_the_notes() {
    let case = Case::new();
    case.on_branch("notes drop NXS-1", |r| {
        r.write("release-notes/0.700.0.md", "# 0.700.0\n\nNXS-10 only.\n")
    });
    let report = case.check(&case.opts("2026-12-01T00:00:00Z"));
    let (notes, evidence) = row(&report, 5);
    assert_eq!(notes, "FAIL");
    assert!(
        evidence.contains(
            "changes/a-break.md (breaking): none of NXS-1 is in release-notes/0.700.0.md"
        ),
        "NXS-10 does not mention NXS-1: {evidence}"
    );
    assert_eq!(report.failed, [5]);
    case.on_branch("final notes", |r| {
        r.remove("changes/a-break.md");
    });
    let (notes, evidence) = row(&case.check(&case.opts("2026-12-01T00:00:00Z")), 5);
    assert_eq!(notes, "MANUAL");
    assert!(evidence.contains("fragments already removed"), "{evidence}");
}

#[test]
fn overrides_say_the_table_is_no_evidence() {
    let case = Case::new();
    let mut opts = case.opts("2026-12-01T00:00:00Z");
    opts.overrides = vec!["PROMOTION_CHECK_GH".into(), "--now".into()];
    let report = case.check(&opts);
    assert!(
        report
            .header
            .contains("overrides in effect: PROMOTION_CHECK_GH, --now; this table is not evidence for a release"),
        "{}",
        report.header
    );
}

#[test]
fn timestamps_are_read_as_utc() {
    assert_eq!(unix_seconds("1970-01-01T00:00:00Z"), Some(0));
    assert_eq!(unix_seconds("2026-12-20T12:00:00Z"), Some(1_797_768_000));
    assert_eq!(unix_seconds("2024-02-29T00:00:01Z"), Some(1_709_164_801));
    assert_eq!(unix_seconds("2026-12-20"), None);
    assert_eq!(unix_seconds("2026-13-01T00:00:00Z"), None);
}

#[test]
fn now_is_written_as_it_is_read() {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs() as i64;
    let read = unix_seconds(&now_utc()).expect("now_utc writes YYYY-MM-DDTHH:MM:SSZ");
    assert!((read - secs).abs() <= 2, "{read} vs {secs}");
}

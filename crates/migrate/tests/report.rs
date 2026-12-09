//! NXS-189: the report `nxs migrate` prints (RFC 0008, "What the move reports"): its fields in the
//! RFC's order, every array present, and `reports` ordered by `kind`, then by the report's own
//! keys, bytewise.

use nexus_flow_migrate::report::{Counts, MigrationReport, Report, ReportState, WorkspaceInfo};
use serde_json::{json, Value};

fn workspace() -> WorkspaceInfo {
    WorkspaceInfo {
        path: ".nxs".to_owned(),
        id: "stream".to_owned(),
        replica: "uuid".to_owned(),
        prefix: "6j6v".to_owned(),
        plugin: "issue-tracker".to_owned(),
        schema: 9,
    }
}

fn report(reports: Vec<Report>) -> MigrationReport {
    MigrationReport {
        state: ReportState::Complete,
        workspace: Some(workspace()),
        space: "space".to_owned(),
        run: Some("run".to_owned()),
        member: Some("member".to_owned()),
        tag: Some("mg".to_owned()),
        counts: Counts::default(),
        verified: true,
        reports,
        mismatches: Vec::new(),
    }
}

#[test]
fn the_report_prints_the_rfc_fields_in_order_with_every_array_present() {
    let text = report(Vec::new()).to_json();

    assert_eq!(
        text,
        concat!(
            r#"{"state":"complete","#,
            r#""workspace":{"path":".nxs","id":"stream","replica":"uuid","prefix":"6j6v","plugin":"issue-tracker","schema":9},"#,
            r#""space":"space","run":"run","member":"member","tag":"mg","#,
            r#""counts":{"ops":0,"applied":0,"no_effect":0,"dropped":0,"withheld":0,"late":0,"late_conflicts":0,"#,
            r#""chat_ops_skipped":0,"tickets":0,"notes":0,"memories":0,"decision_files":0},"#,
            r#""verified":true,"reports":[],"mismatches":[]}"#
        )
    );
}

#[test]
fn every_kind_prints_its_rfc_fields() {
    let reports = vec![
        Report::ParkedWork {
            branch: "nxs/park/a".to_owned(),
            commit: "abc".to_owned(),
        },
        Report::SecondWorkingCopy {
            path: "../repo-v2".to_owned(),
            clean: false,
        },
        Report::OtherReplicas {
            site: 3,
            prefix: "k2p9".to_owned(),
            last_op_at: "2025-01-01T00:00:00Z".to_owned(),
        },
        Report::Dropped {
            ticket: "mg.17".to_owned(),
            what: "list_field".to_owned(),
            field: "tags".to_owned(),
            value: json!(["a", "b"]),
        },
        Report::LateConflict {
            ticket: "mg.4".to_owned(),
            field: "title".to_owned(),
            v1: Some("old".to_owned()),
            v2: None,
        },
        Report::ForgottenMemory {
            key: "auth".to_owned(),
            introduction: "Auth".to_owned(),
            body: "Tokens".to_owned(),
            forgotten_at: "2025-02-01T00:00:00Z".to_owned(),
        },
        Report::UnresolvedSupersedes {
            decision: "2025-01-01-NXS-1-a".to_owned(),
            names: "2024-01-01-gone.md".to_owned(),
        },
        Report::V1WorkspaceElsewhere {
            path: "/home/ana/other/.nxs".to_owned(),
        },
        Report::V1Binary {
            path: "/usr/local/bin/nxf".to_owned(),
            version: Some("1.4.0".to_owned()),
        },
        Report::V1Service { registered: true },
    ];

    let value: Value = serde_json::from_str(&report(reports).to_json()).unwrap();

    assert_eq!(
        value["reports"],
        json!([
            { "kind": "dropped", "ticket": "mg.17", "what": "list_field", "field": "tags", "value": ["a", "b"] },
            { "kind": "forgotten_memory", "key": "auth", "introduction": "Auth", "body": "Tokens", "forgotten_at": "2025-02-01T00:00:00Z" },
            { "kind": "late_conflict", "ticket": "mg.4", "field": "title", "v1": "old", "v2": null },
            { "kind": "other_replicas", "site": 3, "prefix": "k2p9", "last_op_at": "2025-01-01T00:00:00Z" },
            { "kind": "parked_work", "branch": "nxs/park/a", "commit": "abc" },
            { "kind": "second_working_copy", "path": "../repo-v2", "clean": false },
            { "kind": "unresolved_supersedes", "decision": "2025-01-01-NXS-1-a", "names": "2024-01-01-gone.md" },
            { "kind": "v1_binary", "path": "/usr/local/bin/nxf", "version": "1.4.0" },
            { "kind": "v1_service", "registered": true },
            { "kind": "v1_workspace_elsewhere", "path": "/home/ana/other/.nxs" }
        ])
    );
}

#[test]
fn reports_of_one_kind_are_ordered_by_their_own_keys_bytewise() {
    let binary = |path: &str, version: &str| Report::V1Binary {
        path: path.to_owned(),
        version: Some(version.to_owned()),
    };
    let reports = vec![
        binary("/usr/bin/nxm", "1.0.0"),
        binary("/opt/bin/nxs", "1.2.0"),
        binary("/usr/bin/nxf", "1.0.0"),
        binary("/usr/bin/nxf", "0.9.0"),
        Report::ParkedWork {
            branch: "nxs/park/b".to_owned(),
            commit: "1".to_owned(),
        },
        Report::ParkedWork {
            branch: "nxs/park/B".to_owned(),
            commit: "2".to_owned(),
        },
    ];

    let value: Value = serde_json::from_str(&report(reports).to_json()).unwrap();

    let order: Vec<String> = value["reports"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| {
            let first = r.get("branch").or(r.get("path")).unwrap();
            let second = r.get("commit").or(r.get("version")).unwrap();
            format!("{} {}", first.as_str().unwrap(), second.as_str().unwrap())
        })
        .collect();
    assert_eq!(
        order,
        [
            "nxs/park/B 2",
            "nxs/park/b 1",
            "/opt/bin/nxs 1.2.0",
            "/usr/bin/nxf 0.9.0",
            "/usr/bin/nxf 1.0.0",
            "/usr/bin/nxm 1.0.0",
        ]
    );
}

#[test]
fn the_report_reads_back_what_it_printed() {
    let printed = report(vec![Report::V1Service { registered: false }]);

    let read = MigrationReport::from_json(&printed.to_json()).unwrap();

    assert_eq!(read, printed);
}

#[test]
fn every_state_prints_its_rfc_name() {
    let names: Vec<String> = [
        ReportState::Complete,
        ReportState::AlreadyComplete,
        ReportState::CaughtUp,
        ReportState::Checked,
        ReportState::Undone,
    ]
    .into_iter()
    .map(|state| {
        serde_json::to_value(state)
            .unwrap()
            .as_str()
            .unwrap()
            .to_owned()
    })
    .collect();

    assert_eq!(
        names,
        [
            "complete",
            "already_complete",
            "caught_up",
            "checked",
            "undone"
        ]
    );
}

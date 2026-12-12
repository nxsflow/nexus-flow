use super::*;

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

const INDEX: &str = r#"{"releases": [
  {"version": "0.700.0-beta.1", "stage": "beta", "tag": "v0.700.0-beta.1", "date": "2027-01-11"},
  {"version": "0.700.0-beta.2", "stage": "beta", "tag": "v0.700.0-beta.2", "date": "2027-01-18"},
  {"version": "0.700.0", "stage": "release", "tag": "v0.700.0", "date": "2027-01-25"},
  {"version": "0.701.0-beta.1", "stage": "beta", "tag": "v0.701.0-beta.1", "date": "2027-02-01"}
]}"#;

#[test]
fn an_index_holds_betas_and_stables() {
    let entries = parse(INDEX).unwrap();
    assert_eq!(entries.len(), 4);
    assert_eq!(
        entries[0],
        Entry {
            version: v("0.700.0-beta.1"),
            ring: Ring::Beta,
            date: "2027-01-11".into(),
            relay: None,
        }
    );
    assert_eq!(entries[2].ring, Ring::Stable);
    assert_eq!(entries[2].version, v("0.700.0"));
}

#[test]
fn the_previous_release_of_a_ring_is_the_newest_older_entry_of_that_ring() {
    let entries = parse(INDEX).unwrap();
    assert_eq!(
        previous(&entries, Ring::Beta, v("0.701.0-beta.2")),
        Some(v("0.701.0-beta.1"))
    );
    assert_eq!(
        previous(&entries, Ring::Beta, v("0.701.0-beta.1")),
        Some(v("0.700.0-beta.2"))
    );
    assert_eq!(
        previous(&entries, Ring::Stable, v("0.701.0")),
        Some(v("0.700.0"))
    );
    assert_eq!(previous(&entries, Ring::Stable, v("0.700.0")), None);
    assert_eq!(previous(&[], Ring::Beta, v("0.700.0-beta.1")), None);
}

#[test]
fn an_entry_whose_stage_does_not_match_its_version_is_refused() {
    for (entry, needle) in [
        (
            r#"{"version": "0.700.0", "stage": "beta", "tag": "v0.700.0", "date": "2027-01-11"}"#,
            "stage",
        ),
        (
            r#"{"version": "0.700.0-beta.1", "stage": "release", "tag": "v0.700.0-beta.1", "date": "2027-01-11"}"#,
            "stage",
        ),
        (
            r#"{"version": "0.700.0-alpha.1", "stage": "alpha", "tag": "v0.700.0-alpha.1", "date": "2027-01-11"}"#,
            "alpha",
        ),
        (
            r#"{"version": "0.700.0", "stage": "release", "tag": "v0.699.0", "date": "2027-01-11"}"#,
            "tag",
        ),
        (
            r#"{"version": "0.700.0", "stage": "release", "tag": "v0.700.0"}"#,
            "date",
        ),
        (
            r#"{"version": "0.700", "stage": "release", "tag": "v0.700", "date": "2027-01-11"}"#,
            "0.700",
        ),
    ] {
        let err = format!(
            "{:#}",
            parse(&format!("{{\"releases\": [{entry}]}}")).unwrap_err()
        );
        assert!(err.contains(needle), "{entry}: {err}");
    }
}

#[test]
fn an_index_without_a_releases_list_is_refused() {
    let err = format!("{:#}", parse("{}").unwrap_err());
    assert!(err.contains("releases"), "{err}");
    assert!(parse("not json").is_err());
}

#[test]
fn the_committed_index_parses_and_every_entry_has_its_notes_file() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = std::fs::read_to_string(root.join("release-notes/index.json")).unwrap();
    for entry in parse(&text).unwrap() {
        let file = root.join(format!("release-notes/{}.md", entry.version.plain()));
        assert!(
            file.is_file(),
            "{} has no {}",
            entry.version,
            file.display()
        );
    }
}

#[test]
fn an_entry_carries_the_relay_it_needs_and_an_older_one_has_none() {
    let text = r#"{"releases": [
  {"version": "0.700.0-beta.1", "stage": "beta", "tag": "v0.700.0-beta.1", "date": "2027-01-11"},
  {"version": "0.700.0-beta.2", "stage": "beta", "tag": "v0.700.0-beta.2", "date": "2027-01-18",
   "relay": {"ncdb_relay": "0.5.0-beta.2", "protocol": 1}}
]}"#;
    let entries = parse(text).unwrap();
    assert_eq!(entries[0].relay, None);
    assert_eq!(
        entries[1].relay,
        Some(Relay {
            ncdb_relay: "0.5.0-beta.2".into(),
            protocol: 1,
        })
    );
}

#[test]
fn a_malformed_relay_is_refused() {
    for relay in [
        r#""0.5.0-beta.2""#,
        r#"{"protocol": 1}"#,
        r#"{"ncdb_relay": "0.5.0-beta.2"}"#,
        r#"{"ncdb_relay": "0.5.0-beta.2", "protocol": "1"}"#,
        r#"{"ncdb_relay": "0.5.0-beta.2", "protocol": 0}"#,
        r#"{"ncdb_relay": "", "protocol": 1}"#,
        r#"{"ncdb_relay": "0.5.0-beta.2", "protocol": 1, "max": "0.6.0"}"#,
    ] {
        let entry = format!(
            r#"{{"version": "0.700.0", "stage": "release", "tag": "v0.700.0", "date": "2027-01-25", "relay": {relay}}}"#
        );
        let err = format!(
            "{:#}",
            parse(&format!("{{\"releases\": [{entry}]}}")).unwrap_err()
        );
        assert!(err.contains("relay"), "{relay}: {err}");
    }
}

/// Every published release names the relay it needs (NXS-445). 0.700.0-beta.1 was indexed before
/// commit-back wrote it, and got the value its tag's lock pins once.
#[test]
fn every_committed_entry_names_the_relay_it_needs() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
    let text = std::fs::read_to_string(root.join("release-notes/index.json")).unwrap();
    for entry in parse(&text).unwrap() {
        let relay = entry
            .relay
            .unwrap_or_else(|| panic!("{} has no relay", entry.version));
        assert!(
            crate::relay::PROTOCOLS
                .iter()
                .any(|(v, p)| *v == relay.ncdb_relay && *p == relay.protocol),
            "{}: {relay:?} is no checked row of PROTOCOLS",
            entry.version
        );
    }
}

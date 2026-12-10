//! What NXS-423 asks of release.yml's trigger, read from the file GitHub runs: a pushed alpha tag
//! starts no release run, and every other `v*` tag still does.
//!
//! The tags are matched the way GitHub matches a `push.tags` filter: the patterns are read in
//! order, a tag matches a pattern when the pattern's `*` covers any run of characters but `/`,
//! and a later pattern overrides an earlier one, a `!` pattern taking the tag out again.

use std::path::Path;

use serde_yaml::Value;

fn release_tag_filters() -> Vec<String> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../.github/workflows/release.yml");
    let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path:?}: {e}"));
    let wf: Value = serde_yaml::from_str(&text).unwrap();
    // serde_yaml 0.9 reads the YAML 1.2 key `on` as a string, not as YAML 1.1's `true`.
    wf["on"]["push"]["tags"]
        .as_sequence()
        .expect("release.yml: on.push.tags is a list")
        .iter()
        .map(|p| p.as_str().unwrap().to_string())
        .collect()
}

/// GitHub's `*`: any run of characters but `/`. Every other character in these patterns is
/// literal.
fn glob(pattern: &[u8], tag: &[u8]) -> bool {
    match pattern.split_first() {
        None => tag.is_empty(),
        Some((b'*', rest)) => (0..=tag.len())
            .take_while(|&i| i == 0 || tag[i - 1] != b'/')
            .any(|i| glob(rest, &tag[i..])),
        Some((c, rest)) => tag.first() == Some(c) && glob(rest, &tag[1..]),
    }
}

fn starts_a_run(filters: &[String], tag: &str) -> bool {
    filters
        .iter()
        .fold(false, |on, f| match f.strip_prefix('!') {
            Some(neg) if glob(neg.as_bytes(), tag.as_bytes()) => false,
            None if glob(f.as_bytes(), tag.as_bytes()) => true,
            _ => on,
        })
}

#[test]
fn the_matcher_reads_patterns_in_order() {
    let f = |v: &[&str]| v.iter().map(|s| s.to_string()).collect::<Vec<_>>();
    assert!(starts_a_run(&f(&["v*"]), "v1.0.0"));
    assert!(!starts_a_run(&f(&["v*"]), "x1.0.0"));
    assert!(!starts_a_run(&f(&["v*"]), "v1/0"));
    assert!(!starts_a_run(&f(&["v*", "!v*-alpha.*"]), "v1.0.0-alpha.1"));
    assert!(starts_a_run(&f(&["!v*-alpha.*", "v*"]), "v1.0.0-alpha.1"));
}

#[test]
fn an_alpha_tag_starts_no_release_run() {
    let filters = release_tag_filters();
    for tag in ["v0.700.0-alpha.1", "v0.700.0-alpha.12", "v1.2.3-alpha.1"] {
        assert!(
            !starts_a_run(&filters, tag),
            "release.yml's push.tags {filters:?} would start a release run on the alpha tag {tag}"
        );
    }
}

#[test]
fn beta_and_stable_tags_still_start_a_release_run() {
    let filters = release_tag_filters();
    for tag in ["v0.700.0", "v0.700.0-beta.1", "v1.2.3", "v0.225.0"] {
        assert!(
            starts_a_run(&filters, tag),
            "release.yml's push.tags {filters:?} no longer starts a release run on {tag}"
        );
    }
}

//! Which manufakt.io stages a build offers (RFC 0012, "Which endpoints a build offers"; NXS-536):
//! an alpha or a beta offers staging, a stable build prod, and a build from source, which carries
//! no release mark, offers both.

use nxs::manufaktio::ring::offered;

#[test]
fn an_alpha_or_a_beta_offers_staging_alone() {
    assert_eq!(offered("0.702.0-alpha.3", true), ["staging"]);
    assert_eq!(offered("0.702.0-beta.1", true), ["staging"]);
}

#[test]
fn a_stable_build_offers_prod_alone() {
    assert_eq!(offered("0.702.0", true), ["prod"]);
}

#[test]
fn a_build_from_source_offers_both_stages_whatever_its_version() {
    assert_eq!(offered("0.702.0", false), ["staging", "prod"]);
    assert_eq!(offered("0.702.0-beta.1", false), ["staging", "prod"]);
}

#[test]
fn this_test_build_carries_no_release_mark() {
    assert_eq!(nxs::manufaktio::ring::of_build(), ["staging", "prod"]);
}

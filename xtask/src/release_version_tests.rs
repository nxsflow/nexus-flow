use super::*;

fn v(s: &str) -> Version {
    Version::parse(s).unwrap()
}

#[test]
fn parses_the_three_stages_and_prints_them_back() {
    for s in ["0.700.0", "0.700.0-alpha.1", "0.700.0-beta.12", "1.2.3"] {
        assert_eq!(v(s).to_string(), s);
    }
    assert_eq!(
        v("0.700.0-alpha.3"),
        Version {
            major: 0,
            minor: 700,
            patch: 0,
            stage: Stage::Alpha(3)
        }
    );
    assert_eq!(v("1.2.3").stage, Stage::Release);
    assert_eq!(v("1.2.3-beta.2").stage, Stage::Beta(2));
}

#[test]
fn refuses_every_other_shape() {
    for bad in [
        "",
        "0.700",
        "v0.700.0",
        "0.700.0.1",
        "0.700.0-rc.1",
        "0.700.0-alpha",
        "0.700.0-alpha.",
        "0.700.0-alpha.0",
        "0.700.0-alpha.01",
        "0.700.0-beta.x",
        "0.700.0+build",
        "01.2.3",
        "99999999999999999999.0.0",
    ] {
        assert!(Version::parse(bad).is_err(), "{bad:?} should be refused");
    }
}

#[test]
fn a_tag_is_v_and_a_version() {
    assert_eq!(
        Version::from_tag("v0.700.0-alpha.2").unwrap(),
        v("0.700.0-alpha.2")
    );
    assert!(Version::from_tag("0.700.0").is_err());
    assert!(Version::from_tag("v0.700").is_err());
}

#[test]
fn orders_alpha_before_beta_before_the_release() {
    assert!(v("0.700.0-alpha.9") < v("0.700.0-alpha.10"));
    assert!(v("0.700.0-alpha.10") < v("0.700.0-beta.1"));
    assert!(v("0.700.0-beta.2") < v("0.700.0"));
    assert!(v("0.700.0") < v("0.700.1-alpha.1"));
    assert!(v("0.225.0") < v("0.700.0-alpha.1"));
    assert!(v("0.9.0") < v("0.10.0"));
}

#[test]
fn plain_drops_the_stage() {
    assert_eq!(v("0.700.0-beta.3").plain(), v("0.700.0"));
}

#[test]
fn bump_for_follows_the_fragment_types() {
    use Kind::*;
    assert_eq!(v("0.700.0").bump_for(&[]), v("0.700.1"));
    assert_eq!(
        v("0.700.0").bump_for(&[Fix, Internal, Security]),
        v("0.700.1")
    );
    assert_eq!(v("0.700.3").bump_for(&[Fix, Feature]), v("0.701.0"));
    // Before 1.0 a break raises the minor, from 1.0 on the major.
    assert_eq!(v("0.700.3").bump_for(&[Breaking, Fix]), v("0.701.0"));
    assert_eq!(v("1.4.2").bump_for(&[Feature, Breaking]), v("2.0.0"));
    assert_eq!(v("1.4.2").bump_for(&[Deprecation]), v("1.4.3"));
}

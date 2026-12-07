//! Which versions an install takes. v2 is released as `X.Y.Z-alpha.N`, `X.Y.Z-beta.N` and `X.Y.Z`
//! (NXS-350). The `stable` channel takes `X.Y.Z` only, `beta` takes a beta or a release, and an
//! alpha, or any other form, is never taken. Only a strictly newer version is taken, so the client
//! never downgrades, whatever a server answers.

use super::Channel;

/// What follows `X.Y.Z`, ordered as a release sorts them: an alpha before a beta of the same
/// `X.Y.Z`, a beta before the release.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Pre {
    Alpha(u64),
    Beta(u64),
    Release,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
struct Version {
    major: u64,
    minor: u64,
    patch: u64,
    pre: Pre,
}

/// `X.Y.Z`, `X.Y.Z-beta.N` or `X.Y.Z-alpha.N`; anything else is `None`.
fn parse(s: &str) -> Option<Version> {
    let (core, pre) = match s.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (s, None),
    };
    let mut parts = core.split('.');
    let mut number = || -> Option<u64> {
        let p = parts.next()?;
        (!p.is_empty() && p.bytes().all(|b| b.is_ascii_digit()))
            .then(|| p.parse().ok())
            .flatten()
    };
    let (major, minor, patch) = (number()?, number()?, number()?);
    if parts.next().is_some() {
        return None;
    }
    let pre = match pre {
        None => Pre::Release,
        Some(pre) => {
            let (kind, n) = pre.split_once('.')?;
            if n.is_empty() || !n.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            let n = n.parse().ok()?;
            match kind {
                "alpha" => Pre::Alpha(n),
                "beta" => Pre::Beta(n),
                _ => return None,
            }
        }
    };
    Some(Version {
        major,
        minor,
        patch,
        pre,
    })
}

/// Whether an install on `channel` at `current` takes `candidate`: the candidate is a form the
/// channel carries and strictly newer than `current`. Input that does not parse is never taken.
pub fn takes(channel: Channel, current: &str, candidate: &str) -> bool {
    let (Some(current), Some(candidate)) = (parse(current), parse(candidate)) else {
        return false;
    };
    let carried = match candidate.pre {
        Pre::Release => true,
        Pre::Beta(_) => channel == Channel::Beta,
        Pre::Alpha(_) => false,
    };
    carried && candidate > current
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_release_sorts_after_its_betas_and_its_betas_after_its_alphas() {
        let v = |s| parse(s).unwrap();
        assert!(v("0.700.0-alpha.9") < v("0.700.0-beta.1"));
        assert!(v("0.700.0-beta.1") < v("0.700.0-beta.2"));
        assert!(v("0.700.0-beta.10") > v("0.700.0-beta.9"));
        assert!(v("0.700.0-beta.2") < v("0.700.0"));
        assert!(v("0.700.0") < v("0.700.1-alpha.1"));
        assert!(v("0.225.0") < v("0.700.0-beta.1"));
    }

    #[test]
    fn other_forms_do_not_parse() {
        for s in [
            "v0.700.0",
            "0.700",
            "0.700.0.1",
            "0.700.0-rc.1",
            "0.700.0-beta",
            "0.700.0-beta.",
            "0.700.0-beta.x",
            "0.700.+1",
            "",
        ] {
            assert_eq!(parse(s), None, "{s}");
        }
    }

    #[test]
    fn stable_takes_releases_only_and_beta_takes_betas_too() {
        assert!(takes(Channel::Stable, "0.225.0", "0.700.0"));
        assert!(!takes(Channel::Stable, "0.225.0", "0.700.0-beta.1"));
        assert!(takes(Channel::Beta, "0.225.0", "0.700.0-beta.1"));
        assert!(takes(Channel::Beta, "0.700.0-beta.1", "0.700.0"));
        assert!(takes(Channel::Beta, "0.700.0-alpha.4", "0.700.0-beta.1"));
    }

    #[test]
    fn an_alpha_is_taken_on_no_channel() {
        for channel in [Channel::Stable, Channel::Beta] {
            assert!(!takes(channel, "0.225.0", "0.700.0-alpha.1"));
            assert!(!takes(channel, "0.700.0-alpha.1", "0.700.0-alpha.2"));
        }
    }

    #[test]
    fn nothing_older_or_equal_is_taken() {
        assert!(!takes(Channel::Beta, "0.700.0", "0.700.0"));
        assert!(!takes(Channel::Beta, "0.700.0", "0.700.0-beta.3"));
        assert!(!takes(Channel::Stable, "0.700.1", "0.700.0"));
        assert!(!takes(Channel::Beta, "garbage", "0.700.0"));
    }
}

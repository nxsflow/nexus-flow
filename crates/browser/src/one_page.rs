//! What the calls for the one page of a session that starts a project answer (NXS-607; RFC 0012,
//! "The browser package's calls for the one page"), tested natively: the check of the repository
//! the session's link names ([`checked_origin`]), the spaces of that origin the account holds
//! ([`Found`]), and the refusals of these calls by kind.

use std::net::IpAddr;

use nexus_flow_facade::RepositoryOrigin;

use crate::Failure;

/// The origin `{ host, org, repo }` a session's link names, when it holds (RFC 0012, "How the
/// browser checks the repository it shows"): the parts, cut again by "The parts", give the same
/// parts, so the host is in lower case without a user or port, no segment is empty, `.` or `..`,
/// and the repository carries no `.git`; and the host is no loopback, which names a proxy of the
/// session's environment and not a forge. A private address stays allowed. Anything else is
/// `origin-invalid`.
pub fn checked_origin(host: &str, org: &str, repo: &str) -> Result<RepositoryOrigin, Failure> {
    let given = RepositoryOrigin {
        host: host.to_owned(),
        org: org.to_owned(),
        repo: repo.to_owned(),
    };
    let cut = (!repo.contains('/'))
        .then(|| RepositoryOrigin::parse(&format!("https://{host}/{org}/{repo}")))
        .flatten();
    if cut.as_ref() != Some(&given) || loopback(host) {
        return Err(origin_invalid());
    }
    Ok(given)
}

/// Whether `host` names this machine: `localhost`, a name below it, or a loopback or unspecified
/// address.
fn loopback(host: &str) -> bool {
    if host == "localhost" || host.ends_with(".localhost") {
        return true;
    }
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    bare.parse::<IpAddr>()
        .is_ok_and(|ip| ip.is_loopback() || ip.is_unspecified())
}

/// The link's repository does not cut into an origin, or names a loopback host.
fn origin_invalid() -> Failure {
    Failure {
        kind: "origin-invalid",
        message: "the link's repository is not a host, org and repo of a forge".to_owned(),
    }
}

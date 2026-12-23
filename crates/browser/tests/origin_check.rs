//! The repository a session's link names (NXS-607; RFC 0012, "How the browser checks the
//! repository it shows"), tested natively: `findRepositorySpaces` and `createRepositorySpace` take
//! `{ host, org, repo }` only when the parts cut again by "The parts" give the same parts, and
//! the host is no loopback, which names a proxy of the session's environment and not a forge. A
//! private address stays allowed. Anything else rejects with `origin-invalid`.

use nexus_flow_browser::checked_origin;

fn kind(host: &str, org: &str, repo: &str) -> Option<&'static str> {
    checked_origin(host, org, repo).err().map(|f| f.kind)
}

#[test]
fn parts_that_hold_are_taken_as_they_are() {
    let origin = checked_origin("github.com", "NxsFlow", "Nexus-Flow").unwrap();
    assert_eq!(
        (
            origin.host.as_str(),
            origin.org.as_str(),
            origin.repo.as_str()
        ),
        ("github.com", "NxsFlow", "Nexus-Flow")
    );
    assert_eq!(kind("gitlab.example.org", "group/sub", "project"), None);
    assert_eq!(
        kind("10.0.0.7", "team", "forge"),
        None,
        "a private address stays"
    );
}

#[test]
fn parts_that_do_not_cut_into_an_origin_are_refused() {
    for (host, org, repo) in [
        ("", "org", "repo"),
        ("github.com", "", "repo"),
        ("github.com", "org", ""),
        ("GitHub.com", "org", "repo"),
        ("github.com:22", "org", "repo"),
        ("user@github.com", "org", "repo"),
        ("github.com/x", "org", "repo"),
        ("github.com", "org//sub", "repo"),
        ("github.com", "..", "repo"),
        ("github.com", "org", "repo.git"),
        ("github.com", "org", "re/po"),
    ] {
        assert_eq!(
            kind(host, org, repo),
            Some("origin-invalid"),
            "{host} {org} {repo}"
        );
    }
}

#[test]
fn a_loopback_host_is_refused() {
    for host in [
        "localhost",
        "proxy.localhost",
        "127.0.0.1",
        "127.1.2.3",
        "[::1]",
        "0.0.0.0",
    ] {
        assert_eq!(kind(host, "org", "repo"), Some("origin-invalid"), "{host}");
    }
}

//! How a remote's URL is cut into host, org and repo, and when two origins are the same (RFC 0012,
//! "The repository's origin in the space", "The parts", "When two origins are the same").

use nexus_flow_store::origin::Origin;

fn parts(url: &str) -> Option<(String, String, String)> {
    Origin::parse(url).map(|o| (o.host, o.org, o.repo))
}

fn some(host: &str, org: &str, repo: &str) -> Option<(String, String, String)> {
    Some((host.to_owned(), org.to_owned(), repo.to_owned()))
}

#[test]
fn the_scp_form_gives_host_org_and_repo_without_git() {
    assert_eq!(
        parts("git@github.com:nxsflow/nexus-flow.git"),
        some("github.com", "nxsflow", "nexus-flow")
    );
}

#[test]
fn the_https_form_gives_the_same_parts_with_and_without_git() {
    assert_eq!(
        parts("https://github.com/nxsflow/nexus-flow"),
        some("github.com", "nxsflow", "nexus-flow")
    );
    assert_eq!(
        parts("https://github.com/nxsflow/nexus-flow.git"),
        some("github.com", "nxsflow", "nexus-flow")
    );
}

#[test]
fn the_host_is_lower_case_and_org_and_repo_keep_their_case() {
    assert_eq!(
        parts("https://GitHub.com/NxsFlow/Nexus-Flow.git/"),
        some("github.com", "NxsFlow", "Nexus-Flow")
    );
}

#[test]
fn a_user_a_token_and_a_port_after_a_scheme_are_dropped() {
    assert_eq!(
        parts("ssh://git@github.com:22/nxsflow/nexus-flow.git"),
        some("github.com", "nxsflow", "nexus-flow")
    );
    assert_eq!(
        parts("https://user:secret@github.com/nxsflow/nexus-flow"),
        some("github.com", "nxsflow", "nexus-flow")
    );
    assert_eq!(
        parts("git+ssh://git@example.org:2222/team/tool"),
        some("example.org", "team", "tool")
    );
}

#[test]
fn digits_after_the_colon_of_the_scp_form_are_the_org() {
    assert_eq!(
        parts("host.example:1234/repo.git"),
        some("host.example", "1234", "repo")
    );
}

#[test]
fn a_nested_group_is_the_org() {
    assert_eq!(
        parts("git@gitlab.com:group/sub/project.git"),
        some("gitlab.com", "group/sub", "project")
    );
}

#[test]
fn a_local_path_a_file_url_and_a_short_path_give_no_origin() {
    for url in [
        "/srv/git/project.git",
        "../origin.git",
        "file:///srv/git/project.git",
        "https://github.com/nexus-flow",
        "git@github.com:repo.git",
        "https://github.com//repo",
        "https://github.com/a/../repo",
        "",
    ] {
        assert_eq!(parts(url), None, "{url}");
    }
}

#[test]
fn the_ssh_and_https_forms_and_case_compare_equal_by_key() {
    let keys: Vec<String> = [
        "git@github.com:nxsflow/nexus-flow.git",
        "https://github.com/nxsflow/nexus-flow",
        "https://GitHub.com/NxsFlow/Nexus-Flow.git/",
        "ssh://git@github.com:22/nxsflow/nexus-flow.git",
    ]
    .iter()
    .map(|url| Origin::parse(url).unwrap().key())
    .collect();
    assert!(
        keys.iter().all(|k| k == "github.com/nxsflow/nexus-flow"),
        "{keys:?}"
    );
    assert_ne!(
        Origin::parse("git@github.com:nxsflow/other.git")
            .unwrap()
            .key(),
        keys[0]
    );
}

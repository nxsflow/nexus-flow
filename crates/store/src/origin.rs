//! The repository's origin in the space (RFC 0012, "The repository's origin in the space"): the
//! git remote `origin`, cut into host, org and repo. Only the parts are kept, never the URL, which
//! can carry a token.

/// A repository's origin, as the space keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Origin {
    /// The host, in lower case, without a scheme, user or port, such as `github.com`.
    pub host: String,
    /// Every path segment but the last, joined by `/`: `nxsflow`, or `group/subgroup`.
    pub org: String,
    /// The last path segment, without a trailing `.git`.
    pub repo: String,
}

impl Origin {
    /// The origin a remote's URL gives (RFC 0012, "The parts"): the ssh, scp and https forms,
    /// with the scheme, user, password and a port after a scheme dropped, trailing `/` and one
    /// `.git` taken off the path, and the host in lower case. `None` for a URL without a host,
    /// such as a local path or `file://`, and for a path of fewer than two segments or with a
    /// segment that is empty, `.` or `..`.
    pub fn parse(url: &str) -> Option<Origin> {
        let url = url.trim();
        let (rest, had_scheme) = match url.find("://") {
            Some(i) => {
                let scheme = &url[..i];
                if scheme.eq_ignore_ascii_case("file") {
                    return None;
                }
                (&url[i + 3..], true)
            }
            None => (url, false),
        };
        // A user and password end at an `@` before the first `/`.
        let rest = {
            let path_start = rest.find('/').unwrap_or(rest.len());
            match rest[..path_start].rfind('@') {
                Some(i) => &rest[i + 1..],
                None => rest,
            }
        };
        let (host, path) = if had_scheme {
            let (authority, path) = rest.split_once('/')?;
            // With a scheme, a `:` in the authority starts a port.
            let host = authority.split(':').next().unwrap_or_default();
            (host, path)
        } else {
            // git's scp form, `[user@]host:path`, has no port: the first `:` ends the host, and
            // it must come before any `/`, or the URL is a local path.
            let colon = rest.find(':')?;
            if rest[..colon].contains('/') {
                return None;
            }
            (&rest[..colon], &rest[colon + 1..])
        };
        if host.is_empty() {
            return None;
        }
        let path = path.trim_end_matches('/');
        let path = path.strip_suffix(".git").unwrap_or(path);
        let segments: Vec<&str> = path.split('/').collect();
        if segments.len() < 2
            || segments
                .iter()
                .any(|s| s.is_empty() || *s == "." || *s == "..")
        {
            return None;
        }
        let (repo, org) = segments.split_last()?;
        Some(Origin {
            host: host.to_ascii_lowercase(),
            org: org.join("/"),
            repo: (*repo).to_owned(),
        })
    }

    /// The key two origins are compared by (RFC 0012, "When two origins are the same"):
    /// `<host>/<org>/<repo>`, all in lower case.
    pub fn key(&self) -> String {
        format!("{}/{}/{}", self.host, self.org, self.repo).to_lowercase()
    }
}

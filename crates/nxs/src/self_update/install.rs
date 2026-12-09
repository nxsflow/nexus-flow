//! Fetching and installing a release, as v1 does it: the download is pinned to the origin that was
//! asked, every body is read with a cap, the `nxs` member is unpacked by its exact name with a cap
//! on its size, and the installed binary is replaced by a rename in its own folder, so a failed
//! update leaves it as it was.

use std::io::Read;
use std::path::Path;
use std::time::Duration;

use super::UpdateError;

/// The release's one binary, and the file in the install folder it replaces.
pub const BINARY: &str = "nxs";

/// The most a `/updater` answer may hold; a real one is well under a kilobyte.
const MAX_UPDATER_BYTES: u64 = 256 * 1024;

/// The most a release tarball may hold.
const MAX_TARBALL_BYTES: u64 = 100 * 1024 * 1024;

/// The most the unpacked `nxs` may hold, against a decompression bomb.
const MAX_BINARY_BYTES: u64 = 512 * 1024 * 1024;

/// An HTTP client with finite timeouts, so a hung origin never wedges `nxs`. It reads no proxy
/// from the environment.
pub fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(10))
        .timeout(Duration::from_secs(60))
        .build()
}

/// `GET url` with `query`; `Ok(None)` on HTTP 204, the body on any other success, capped at
/// `max` bytes.
pub fn get(
    agent: &ureq::Agent,
    url: &str,
    query: &[(&str, &str)],
    max: Option<u64>,
) -> Result<Option<Vec<u8>>, UpdateError> {
    let mut request = agent.get(url);
    for (k, v) in query {
        request = request.query(k, v);
    }
    let response = request.call().map_err(|e| match e {
        ureq::Error::Status(code, _) => UpdateError::Http(format!("{url} returned HTTP {code}")),
        ureq::Error::Transport(t) => UpdateError::Http(format!("{url}: {t}")),
    })?;
    if response.status() == 204 {
        return Ok(None);
    }
    let max = max.unwrap_or(MAX_UPDATER_BYTES);
    let mut body = Vec::new();
    response
        .into_reader()
        .take(max + 1)
        .read_to_end(&mut body)
        .map_err(|e| UpdateError::Http(format!("reading {url}: {e}")))?;
    if body.len() as u64 > max {
        return Err(UpdateError::Http(format!(
            "{url} answered more than {max} bytes (refusing)"
        )));
    }
    Ok(Some(body))
}

/// Downloads the release tarball at `url`.
pub fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>, UpdateError> {
    get(agent, url, &[], Some(MAX_TARBALL_BYTES))?
        .ok_or_else(|| UpdateError::Http(format!("{url} returned no release")))
}

/// Whether `url` has the same `scheme://authority` as `base`.
pub fn same_origin(url: &str, base: &str) -> bool {
    fn origin(s: &str) -> Option<&str> {
        let after = s.find("://")? + 3;
        let end = s[after..].find('/').map_or(s.len(), |i| after + i);
        Some(&s[..end])
    }
    matches!((origin(url), origin(base)), (Some(a), Some(b)) if a == b)
}

/// The bytes of the member named exactly `name` in the gzip tar `tar_gz`. A `../` or absolute
/// path never matches.
pub fn extract(tar_gz: &[u8], name: &str) -> Result<Vec<u8>, UpdateError> {
    let mut archive = tar::Archive::new(flate2::read::GzDecoder::new(tar_gz));
    let entries = archive
        .entries()
        .map_err(|e| UpdateError::Io(format!("reading the release tarball: {e}")))?;
    for entry in entries {
        let entry =
            entry.map_err(|e| UpdateError::Io(format!("reading the release tarball: {e}")))?;
        let is_it = entry
            .path()
            .map_err(|e| UpdateError::Io(format!("reading the release tarball: {e}")))?
            .as_os_str()
            == name;
        if is_it {
            let mut bytes = Vec::new();
            entry
                .take(MAX_BINARY_BYTES + 1)
                .read_to_end(&mut bytes)
                .map_err(|e| UpdateError::Io(format!("unpacking {name}: {e}")))?;
            if bytes.len() as u64 > MAX_BINARY_BYTES {
                return Err(UpdateError::Io(format!(
                    "the unpacked {name} exceeds {MAX_BINARY_BYTES} bytes (refusing)"
                )));
            }
            return Ok(bytes);
        }
    }
    Err(UpdateError::MissingBinary(name.to_owned()))
}

/// Replaces `target` with `bytes`, executable: written to a sibling first, then renamed over it.
/// On a failure the sibling is removed and `target` is as it was.
pub fn replace(target: &Path, bytes: &[u8]) -> Result<(), UpdateError> {
    let dir = target
        .parent()
        .ok_or_else(|| UpdateError::Io(format!("{} has no folder", target.display())))?;
    let name = target
        .file_name()
        .and_then(|n| n.to_str())
        .ok_or_else(|| UpdateError::Io(format!("{} has no file name", target.display())))?;
    let temp = dir.join(format!(".{name}.tmp.{}", std::process::id()));
    let result = (|| {
        std::fs::write(&temp, bytes)
            .map_err(|e| UpdateError::Io(format!("writing {}: {e}", temp.display())))?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(&temp, std::fs::Permissions::from_mode(0o755)).map_err(
                |e| UpdateError::Io(format!("making {} executable: {e}", temp.display())),
            )?;
        }
        std::fs::rename(&temp, target)
            .map_err(|e| UpdateError::Io(format!("installing over {}: {e}", target.display())))
    })();
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_origin_is_scheme_and_authority() {
        assert!(same_origin(
            "https://nxsflow.com/nxs/x.tar.gz",
            "https://nxsflow.com/nxs"
        ));
        assert!(!same_origin(
            "https://evil.com/nxs/x.tar.gz",
            "https://nxsflow.com/nxs"
        ));
        assert!(!same_origin(
            "http://nxsflow.com/x",
            "https://nxsflow.com/nxs"
        ));
        assert!(!same_origin(
            "https://nxsflow.com.evil.com/x",
            "https://nxsflow.com"
        ));
        assert!(!same_origin("nxsflow.com/x", "https://nxsflow.com"));
    }
}

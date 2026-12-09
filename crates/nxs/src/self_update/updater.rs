//! One run of the updater: ask `/updater`, decide, and unless only checking, install.

use std::path::PathBuf;

use serde::Deserialize;
use serde::Serialize;

use super::install::{self, BINARY};
use super::{config, verify, version, Channel, UpdateError};

/// The release origin. `NXF_BASE_URL` overrides it, as for v1 and `install.sh`.
pub const DEFAULT_BASE_URL: &str = "https://nxsflow.com/nxs";

/// The release origin the environment names: `NXF_BASE_URL` when set and not empty, else
/// [`DEFAULT_BASE_URL`].
pub fn base_url(env: impl Fn(&str) -> Option<std::ffi::OsString>) -> String {
    env("NXF_BASE_URL")
        .and_then(|v| v.into_string().ok())
        .filter(|v| !v.trim().is_empty())
        .unwrap_or_else(|| DEFAULT_BASE_URL.to_owned())
}

/// Everything a run needs from outside, named, so a test gives each.
#[derive(Debug, Clone)]
pub struct Updater {
    /// The release origin, whose `/updater` is asked and to which the download is pinned.
    pub base_url: String,
    /// The folder of the install's `config.toml` ([`super::config_dir`]).
    pub config_dir: PathBuf,
    /// The folder whose `nxs` an update replaces.
    pub install_dir: PathBuf,
    /// The minisign public key releases are verified with; `None` refuses every update.
    pub public_key: Option<String>,
    /// The installed version.
    pub current_version: String,
}

/// What a run did, as `--json` prints it (v1's keys).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "status", rename_all = "kebab-case")]
pub enum Report {
    /// Nothing the channel carries is newer than the installed version.
    UpToDate {
        current_version: String,
        channel: Channel,
    },
    /// A newer version is on the channel; only a check reports this.
    #[serde(rename = "update-available")]
    Available {
        current_version: String,
        latest_version: String,
        channel: Channel,
        pub_date: String,
        notes: String,
        url: String,
    },
    /// The newer version was verified and installed.
    Updated {
        previous_version: String,
        new_version: String,
        channel: Channel,
    },
}

/// The `/updater` answer to a request that has an offer (v1's contract).
#[derive(Debug, Clone, Deserialize)]
struct Offer {
    version: String,
    pub_date: String,
    notes: String,
    url: String,
    sha256: String,
    signature: String,
}

impl Updater {
    /// Runs the updater on the install's channel, or on `requested`, which is stored for later
    /// runs. With `check`, it reports and changes nothing but the stored channel.
    pub fn run(&self, requested: Option<Channel>, check: bool) -> Result<Report, UpdateError> {
        let identity = config::install_identity(&self.config_dir, requested)?;
        let channel = identity.channel;
        let agent = install::agent();
        let url = format!("{}/updater", self.base_url.trim_end_matches('/'));
        let answer = install::get(
            &agent,
            &url,
            &[
                ("channel", channel.as_str()),
                ("target", std::env::consts::OS),
                ("arch", std::env::consts::ARCH),
                ("current_version", &self.current_version),
                ("machine_id", &identity.machine_id),
            ],
            None,
        )?;
        let offer = match answer {
            None => None,
            Some(body) => Some(
                serde_json::from_slice::<Offer>(&body)
                    .map_err(|e| UpdateError::Http(format!("malformed /updater answer: {e}")))?,
            ),
        };
        let up_to_date = || Report::UpToDate {
            current_version: self.current_version.clone(),
            channel,
        };
        let Some(offer) =
            offer.filter(|o| version::takes(channel, &self.current_version, &o.version))
        else {
            return Ok(up_to_date());
        };
        if check {
            return Ok(Report::Available {
                current_version: self.current_version.clone(),
                latest_version: offer.version,
                channel,
                pub_date: offer.pub_date,
                notes: offer.notes,
                url: offer.url,
            });
        }

        // Fail-closed before anything is fetched: without a key nothing can be verified.
        let public_key = self.public_key.as_deref().ok_or(UpdateError::NoKey)?;
        if !install::same_origin(&offer.url, &self.base_url) {
            return Err(UpdateError::UntrustedOrigin {
                url: offer.url,
                expected: self.base_url.clone(),
            });
        }
        let tarball = install::download(&agent, &offer.url)?;
        verify::verify_artifact(&tarball, &offer.sha256, &offer.signature, Some(public_key))?;
        let binary = install::extract(&tarball, BINARY)?;
        install::replace(&self.install_dir.join(BINARY), &binary)?;
        Ok(Report::Updated {
            previous_version: self.current_version.clone(),
            new_version: offer.version,
            channel,
        })
    }
}

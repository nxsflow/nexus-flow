//! `nxs self-update [--channel beta|stable] [--check]` (NXS-355): v1's command, on the two
//! channels NXS-350 decided. The updater itself is [`crate::self_update`]; this module reads its
//! inputs from the environment and prints its report.

use clap::Args;

use crate::error::{CliError, Kind};
use crate::output::Render;
use crate::self_update::{
    base_url, config_dir, embedded_public_key, Channel, Report, UpdateError, Updater,
};

/// The flags of `nxs self-update`.
#[derive(Debug, Args)]
pub struct SelfUpdateArgs {
    /// The channel to update from, stored for the next runs: beta or stable.
    #[arg(long, value_parser = parse_channel)]
    channel: Option<Channel>,
    /// Only report whether a newer version is on the channel; install nothing.
    #[arg(long)]
    check: bool,
}

/// clap's parser for `--channel`, whose refusal names the two channels.
fn parse_channel(s: &str) -> Result<Channel, String> {
    s.parse()
        .map_err(|e: crate::self_update::UnknownChannel| e.to_string())
}

/// Runs `nxs self-update` with the release origin, config folder and install folder the
/// environment and the running binary give.
pub fn run(args: SelfUpdateArgs) -> Result<Report, CliError> {
    let env = |name: &str| std::env::var_os(name);
    let config_dir = config_dir(env).ok_or_else(|| CliError {
        kind: Kind::Io,
        msg: "cannot find a config folder for the update channel; set HOME or NXF_CONFIG_DIR"
            .into(),
    })?;
    let install_dir = std::env::current_exe()
        .ok()
        .and_then(|exe| exe.parent().map(std::path::Path::to_path_buf))
        .ok_or_else(|| CliError {
            kind: Kind::Io,
            msg: "cannot find the folder nxs is installed in".into(),
        })?;
    let updater = Updater {
        base_url: base_url(env),
        config_dir,
        install_dir,
        public_key: embedded_public_key().map(str::to_owned),
        current_version: env!("CARGO_PKG_VERSION").to_owned(),
    };
    updater
        .run(args.channel, args.check)
        .map_err(CliError::from)
}

impl From<UpdateError> for CliError {
    fn from(e: UpdateError) -> Self {
        CliError {
            kind: if e.is_verification() {
                Kind::Verification
            } else {
                Kind::Io
            },
            msg: e.to_string(),
        }
    }
}

impl Render for Report {
    fn markdown(&self) -> String {
        let line = match self {
            Report::UpToDate {
                current_version,
                channel,
            } => format!("nxs {current_version} is up to date (channel {channel})"),
            Report::Available {
                current_version,
                latest_version,
                channel,
                ..
            } => format!(
                "nxs {latest_version} is available (you have {current_version}, channel \
                 {channel}). Run `nxs self-update` to upgrade."
            ),
            Report::Updated {
                previous_version,
                new_version,
                channel,
            } => format!("updated nxs {previous_version} -> {new_version} (channel {channel})"),
        };
        format!("{line}\n")
    }
}

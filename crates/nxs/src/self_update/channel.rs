//! The two update channels (NXS-350): `beta` and `stable`.

use std::fmt;
use std::str::FromStr;

use serde::{Serialize, Serializer};

/// The channels, most stable first, as `release/channels` lists them. `cargo xtask channels check`
/// keeps this list, that file and install.sh's `NXF_CHANNEL` line in step.
pub const CHANNELS: [&str; 2] = ["stable", "beta"];

/// The ring an install updates from. There is no alpha channel: an alpha is a GitHub prerelease
/// only, and `nxs self-update` never offers one (decided by the owner, NXS-350).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Channel {
    /// Released versions only. The default for an install that chose none.
    #[default]
    Stable,
    /// Betas and released versions.
    Beta,
}

impl Channel {
    /// The channel's name, as `--channel`, the stored config and `/updater` spell it.
    pub fn as_str(self) -> &'static str {
        match self {
            Channel::Stable => "stable",
            Channel::Beta => "beta",
        }
    }
}

impl fmt::Display for Channel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl Serialize for Channel {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.as_str())
    }
}

/// A channel name that is neither `beta` nor `stable`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownChannel(pub String);

impl fmt::Display for UnknownChannel {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "unknown channel `{}`: nxs self-update updates from `{}`",
            self.0,
            CHANNELS.join("` or `")
        )
    }
}

impl std::error::Error for UnknownChannel {}

impl FromStr for Channel {
    type Err = UnknownChannel;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        [Channel::Stable, Channel::Beta]
            .into_iter()
            .find(|c| c.as_str() == s)
            .ok_or_else(|| UnknownChannel(s.to_owned()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_listed_channels_are_the_ones_that_parse() {
        for name in CHANNELS {
            assert_eq!(name.parse::<Channel>().unwrap().as_str(), name);
        }
        assert_eq!(Channel::default().as_str(), CHANNELS[0]);
    }
}

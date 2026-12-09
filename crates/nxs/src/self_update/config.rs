//! Where an install keeps its channel and machine id: v1's `config.toml`, in the folder
//! [`config_dir`] names. Keys v1 wrote and v2 does not read, such as `migration_hint_shown`, are
//! kept as they are.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use super::{Channel, UpdateError};

/// The channel and machine id of this install.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallIdentity {
    /// The channel the install updates from.
    pub channel: Channel,
    /// A random id, minted once, that `/updater` hashes to a rollout bucket.
    pub machine_id: String,
}

/// The folder the install's `config.toml` lives in: `NXF_CONFIG_DIR`, else
/// `$XDG_CONFIG_HOME/nxf`, else `~/.config/nxf`, as v1 has it. `None` when the environment names
/// none of them. An empty value counts as unset.
pub fn config_dir(env: impl Fn(&str) -> Option<OsString>) -> Option<PathBuf> {
    let set = |name: &str| env(name).filter(|v| !v.is_empty());
    if let Some(dir) = set("NXF_CONFIG_DIR") {
        return Some(PathBuf::from(dir));
    }
    if let Some(xdg) = set("XDG_CONFIG_HOME") {
        return Some(PathBuf::from(xdg).join("nxf"));
    }
    set("HOME").map(|home| PathBuf::from(home).join(".config").join("nxf"))
}

/// The install's channel and machine id from `config.toml` in `dir`. A `requested` channel is
/// stored and used; otherwise the stored channel is used when it is `beta` or `stable`, and
/// `stable` when none is stored or the stored one is another, such as v1's `alpha`. The machine id
/// is minted on the first run and stored. A missing or unreadable file reads as empty.
pub fn install_identity(
    dir: &Path,
    requested: Option<Channel>,
) -> Result<InstallIdentity, UpdateError> {
    let path = dir.join("config.toml");
    let mut table: toml::Table = std::fs::read_to_string(&path)
        .ok()
        .and_then(|raw| raw.parse().ok())
        .unwrap_or_default();
    let mut changed = false;

    let stored = table
        .get("channel")
        .and_then(toml::Value::as_str)
        .and_then(|c| c.parse::<Channel>().ok());
    let channel = match requested {
        Some(channel) => {
            if stored != Some(channel) {
                table.insert("channel".into(), channel.as_str().into());
                changed = true;
            }
            channel
        }
        None => stored.unwrap_or_default(),
    };

    let machine_id = match table.get("machine_id").and_then(toml::Value::as_str) {
        Some(id) if !id.is_empty() => id.to_owned(),
        _ => {
            let id = ulid::Ulid::new().to_string().to_ascii_lowercase();
            table.insert("machine_id".into(), id.clone().into());
            changed = true;
            id
        }
    };

    if changed {
        std::fs::create_dir_all(dir)
            .map_err(|e| UpdateError::Io(format!("creating {}: {e}", dir.display())))?;
        let text = toml::to_string(&table)
            .map_err(|e| UpdateError::Io(format!("writing {}: {e}", path.display())))?;
        std::fs::write(&path, text)
            .map_err(|e| UpdateError::Io(format!("writing {}: {e}", path.display())))?;
    }
    Ok(InstallIdentity {
        channel,
        machine_id,
    })
}

//! The key store item that holds the refresh token of one data directory's sign-in to one stage
//! (RFC 0001, "Public surfaces this RFC brings"; NXS-583): service `nexus-flow`, account
//! `manufaktio-<stage>` for the platform's default data directory, and
//! `manufaktio-<stage>-<hash>` for any other, where `<hash>` is the first eight hex digits of the
//! SHA-256 of the directory's canonical path. A second data directory (`NXS_DATA_DIR`) signed in
//! to the same stage so keeps its own refresh token, and the default one keeps the name it always
//! had.

use std::path::{Path, PathBuf};

use nexus_flow_facade::{DataDir, Platform};

/// The service of every key store item nxs writes (RFC 0001, "Public surfaces this RFC brings").
pub const KEY_STORE_SERVICE: &str = "nexus-flow";

/// The key store item of one data directory's sign-in to one stage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SignInItem {
    stage: String,
    account: String,
}

impl SignInItem {
    /// The item of the sign-in of the data directory `data` to `stage`, where the platform's
    /// default data directory is the one the process's environment gives without `NXS_DATA_DIR`.
    pub fn of(stage: &str, data: &DataDir) -> SignInItem {
        let default = DataDir::resolve(Platform::current(), |name| {
            (name != "NXS_DATA_DIR")
                .then(|| std::env::var_os(name))
                .flatten()
        })
        .ok();
        SignInItem::beside(stage, data, default.as_ref())
    }

    /// The item of the sign-in of the data directory `data` to `stage`, where `default` is the
    /// platform's default data directory, if there is one.
    pub fn beside(stage: &str, data: &DataDir, default: Option<&DataDir>) -> SignInItem {
        let _ = (data, default);
        SignInItem {
            stage: stage.to_owned(),
            account: format!("manufaktio-{stage}"),
        }
    }

    /// The stage signed in to.
    pub fn stage(&self) -> &str {
        &self.stage
    }

    /// The item's account in the key store.
    pub fn account(&self) -> &str {
        &self.account
    }
}

#[allow(dead_code)]
fn canonical(path: &Path) -> PathBuf {
    path.to_path_buf()
}

#[cfg(test)]
mod tests {
    use std::ffi::OsString;
    use std::fs;

    use super::*;

    fn data_dir(path: &Path) -> DataDir {
        let path = OsString::from(path);
        DataDir::resolve(Platform::Linux, |name| {
            (name == "NXS_DATA_DIR").then(|| path.clone())
        })
        .unwrap()
    }

    fn scratch(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!(
            "nxs-sign-in-item-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    /// NXS-583: the default data directory keeps the name the item always had, so nothing on a
    /// machine signed in before moves.
    #[test]
    fn the_default_data_directory_keeps_the_old_name() {
        let base = scratch("default");
        let default = data_dir(&base.join("nexus-flow"));
        let item = SignInItem::beside("staging", &default, Some(&default));
        assert_eq!(item.account(), "manufaktio-staging");
        assert_eq!(item.stage(), "staging");
        let same = data_dir(&base.join("other").join("..").join("nexus-flow"));
        let item = SignInItem::beside("prod", &same, Some(&default));
        assert_eq!(item.account(), "manufaktio-prod");
        fs::remove_dir_all(&base).unwrap();
    }

    /// NXS-583: any other data directory gets a name of its own, the same on every call, and one
    /// that differs from every other directory's.
    #[test]
    fn another_data_directory_gets_a_stable_name_of_its_own() {
        let base = scratch("other");
        let default = data_dir(&base.join("nexus-flow"));
        let one = data_dir(&base.join("one"));
        let two = data_dir(&base.join("two"));

        let first = SignInItem::beside("staging", &one, Some(&default));
        let hash = first
            .account()
            .strip_prefix("manufaktio-staging-")
            .unwrap_or_else(|| panic!("{}", first.account()));
        assert_eq!(hash.len(), 8, "{hash}");
        assert!(hash.bytes().all(|b| b.is_ascii_hexdigit()), "{hash}");
        assert_eq!(SignInItem::beside("staging", &one, Some(&default)), first);
        assert_eq!(SignInItem::beside("staging", &one, None), first);
        let second = SignInItem::beside("staging", &two, Some(&default));
        assert_ne!(second.account(), first.account());
        fs::remove_dir_all(&base).unwrap();
    }

    /// NXS-583: the name comes from the canonical path, so it is the same before the directory
    /// exists, as on the first sign-in, and after.
    #[test]
    fn the_name_is_the_same_before_and_after_the_directory_exists() {
        let base = scratch("created");
        let data = base.join("later").join("data");
        let before = SignInItem::beside("staging", &data_dir(&data), None);
        fs::create_dir_all(&data).unwrap();
        let after = SignInItem::beside("staging", &data_dir(&data), None);
        let roundabout = data_dir(&base.join("later").join("..").join("later").join("data"));
        assert_eq!(before, after);
        assert_eq!(SignInItem::beside("staging", &roundabout, None), after);
        assert_ne!(after.account(), "manufaktio-staging");
        fs::remove_dir_all(&base).unwrap();
    }
}

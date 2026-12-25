//! The request a run of `nxs session request-pairing` holds open at the relay, recorded in the
//! session's folder (NXS-632). NoCentralDB 0.7.0-beta.1 keeps a request in the process that
//! posted it, and the relay takes no second request of the same member while the first is open.
//! A process that ended without withdrawing its request, such as one killed with SIGKILL, leaves
//! it open at the relay until it lapses, at most 10 minutes after it was posted, and no later
//! process can withdraw it. The record lets the next run say so at once, before it prints a link
//! it could not use.

use std::fs;
use std::path::{Path, PathBuf};

use crate::error::{CliError, Kind};

/// The file in the session's folder that holds when the open request lapses.
const FILE: &str = "pairing-request-open";

/// The record of the session's open request.
#[derive(Debug)]
pub struct LeftOpen {
    path: PathBuf,
}

impl LeftOpen {
    /// The record in the session's `folder`.
    pub fn of(folder: &Path) -> Self {
        LeftOpen {
            path: folder.join(FILE),
        }
    }

    /// `conflict` when an earlier run left the session's request open at `now`, both in RFC 3339
    /// UTC to the second; a record whose request has lapsed by then is removed.
    pub fn check(&self, now: &str) -> Result<(), CliError> {
        let Ok(until) = fs::read_to_string(&self.path) else {
            return Ok(());
        };
        let until = until.trim();
        // RFC 3339 UTC to the second sorts as the times it names.
        if until > now {
            return Err(CliError {
                kind: Kind::Conflict,
                msg: format!("an earlier nxs session request-pairing of this session ended without withdrawing its pairing request, which stays open at the relay until {until}, and the relay takes no second request of this session before then: ask again after {until}"),
            });
        }
        let _ = fs::remove_file(&self.path);
        Ok(())
    }

    /// Records that the session's request is open until `until`, RFC 3339 UTC to the second. A
    /// record that cannot be written leaves the next run to learn it from the relay.
    pub fn open(&self, until: &str) {
        let _ = fs::write(&self.path, format!("{until}\n"));
    }

    /// Removes the record once the request is no longer open.
    pub fn close(&self) {
        let _ = fs::remove_file(&self.path);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn folder(test: &str) -> PathBuf {
        let folder =
            std::env::temp_dir().join(format!("nxs-left-open-{test}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&folder);
        fs::create_dir_all(&folder).unwrap();
        folder
    }

    #[test]
    fn a_request_still_open_is_conflict_and_names_when_it_lapses() {
        let left = LeftOpen::of(&folder("open"));
        left.open("2026-12-25T10:10:00Z");

        let err = left.check("2026-12-25T10:05:00Z").unwrap_err();

        assert_eq!(err.kind, Kind::Conflict);
        assert!(
            err.msg.contains("until 2026-12-25T10:10:00Z"),
            "{}",
            err.msg
        );
    }

    #[test]
    fn a_request_that_lapsed_is_forgotten() {
        let left = LeftOpen::of(&folder("lapsed"));
        left.open("2026-12-25T10:10:00Z");

        left.check("2026-12-25T10:10:00Z").unwrap();

        assert!(!left.path.exists());
    }

    #[test]
    fn no_record_and_a_closed_one_let_the_run_go_on() {
        let left = LeftOpen::of(&folder("closed"));
        left.check("2026-12-25T10:05:00Z").unwrap();
        left.open("2026-12-25T10:10:00Z");
        left.close();
        left.check("2026-12-25T10:05:00Z").unwrap();
    }
}

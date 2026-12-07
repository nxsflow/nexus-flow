//! A workspace that moved to NoCentralDB (NXS-84, RFC 0008 "The marker" on the `v2` branch).
//!
//! v2's `nxs migrate` moves a v1 workspace into a NoCentralDB space and marks the replica it moved:
//! it writes `.nxs/migrated.toml` beside `db.sqlite` and raises the database's header to a schema
//! no v1 binary speaks, so every older v1 binary refuses the workspace with the skew gate's "written
//! by a newer nxs" message. That message does not mention the move.
//!
//! This release is the last v1 release, and it reads the marker. Instead of refusing, a product
//! store opens the moved workspace READ-ONLY (see
//! [`Store::open_allowing_moved`](crate::store::Store::open_allowing_moved)), so a team can still
//! read its board, its memories and its old chat threads, and says three things: that the workspace
//! moved, to which space, and that `nxs migrate --undo` rolls the move back. Every write is refused
//! with the same explanation, and the files on disk are never written.

use serde::Deserialize;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::OnceLock;

/// The marker's file name, beside `db.sqlite` in the workspace directory.
pub const MARKER_FILE: &str = "migrated.toml";

/// The one marker format this release reads.
pub const MARKER_FORMAT: i64 = 1;

/// What `.nxs/migrated.toml` says about the move (RFC 0008, "The marker").
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
pub struct Moved {
    /// The marker's format; this release reads [`MARKER_FORMAT`].
    pub format: i64,
    /// The NoCentralDB space the workspace moved into.
    pub space: String,
    /// The `migrationRun` object of the move.
    #[serde(default)]
    pub run: String,
    /// When the move started (RFC 3339).
    #[serde(default)]
    pub migrated_at: String,
    /// The `nxs` that moved it (`nxs <version>`).
    #[serde(default)]
    pub by: String,
    /// The database header before the move raised it, which `--undo` restores.
    #[serde(default)]
    pub header: Option<Header>,
}

/// The `[header]` table: the values the move raised, as they were before.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
pub struct Header {
    pub user_version: i64,
    pub application_id: i64,
}

impl Moved {
    /// The marker in workspace directory `dir`: `Ok(None)` when there is none, an error when there
    /// is one this release cannot read — a workspace that says it moved is never opened as if it
    /// had not.
    pub fn read(dir: &Path) -> Result<Option<Moved>, String> {
        let path = dir.join(MARKER_FILE);
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(e) => return Err(unreadable(&path, &e.to_string())),
        };
        let moved: Moved = toml::from_str(&text).map_err(|e| unreadable(&path, &e.to_string()))?;
        if moved.format != MARKER_FORMAT {
            return Err(unreadable(
                &path,
                &format!(
                    "it has format {}, and this nxs reads format {MARKER_FORMAT}; a newer nxs wrote it",
                    moved.format
                ),
            ));
        }
        Ok(Some(moved))
    }

    /// The three things the last v1 release says about a moved workspace: that it moved, to which
    /// space, and that `nxs migrate --undo` rolls the move back.
    pub fn notice(&self) -> String {
        let when = if self.migrated_at.is_empty() {
            String::new()
        } else {
            format!(" on {}", self.migrated_at)
        };
        let by = if self.by.is_empty() {
            "nxs v2".to_string()
        } else {
            self.by.clone()
        };
        format!(
            "this workspace moved to NoCentralDB{when}, into the space {}; this nxs (v1) opens it \
             read-only. To roll the move back, run `nxs migrate --undo` with {by}.",
            self.space
        )
    }

    /// The refusal of a write to a workspace opened read-only because it moved.
    pub fn write_refusal(&self) -> String {
        format!("this write was not made: {}", self.notice())
    }

    /// The refusal of an open that does not read a moved workspace (sync, init, the trust store):
    /// those write to it, so they do not run on it at all.
    pub fn open_refusal(&self) -> String {
        format!(
            "this command does not run on a moved workspace: {}",
            self.notice()
        )
    }
}

fn unreadable(path: &Path, why: &str) -> String {
    format!(
        "{} marks this workspace as moved to NoCentralDB, but this nxs cannot read it ({why}); \
         nothing was opened",
        path.display()
    )
}

/// The payload a refused write panics with, where the write path has no way to hand back an error
/// (`Store::emit`). A binary's panic hook can tell it from a bug by this type and print
/// [`WriteRefused::0`] alone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WriteRefused(pub String);

/// Run a CLI command and hand a write the store refused back as the command's ordinary error
/// ([`ErrorKind::Conflict`](crate::error::ErrorKind::Conflict), carrying the refusal), so it
/// renders and exits like every other refused command. flow's and memory's write paths have no error
/// to return from the store, so the refusal travels as a [`WriteRefused`] panic up to here; any
/// other panic carries on unwinding untouched.
pub fn refused_writes_as_errors<T>(
    command: impl FnOnce() -> crate::error::Result<T>,
) -> crate::error::Result<T> {
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(command)) {
        Ok(result) => result,
        Err(payload) => match payload.downcast::<WriteRefused>() {
            Ok(refused) => Err(crate::error::NxfError::new(
                crate::error::ErrorKind::Conflict,
                refused.0,
            )),
            Err(other) => std::panic::resume_unwind(other),
        },
    }
}

static NOTICE_SINK: OnceLock<fn(&str)> = OnceLock::new();
static NOTICED: AtomicBool = AtomicBool::new(false);

/// Where the notice of a moved workspace goes when a store opens one: the `nxs` binary prints it
/// on standard error. A library that sets nothing says nothing; it can ask the store
/// ([`Store::moved`](crate::store::Store::moved)). The first sink set stays.
pub fn set_notice_sink(sink: fn(&str)) {
    let _ = NOTICE_SINK.set(sink);
}

/// Hand `moved`'s notice to the sink, once per process: a command opens the workspace's store
/// several times, and one notice says it.
pub(crate) fn announce(moved: &Moved) {
    if let Some(sink) = NOTICE_SINK.get() {
        if !NOTICED.swap(true, Ordering::SeqCst) {
            sink(&moved.notice());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MARKER: &str = r#"# .nxs/migrated.toml, written by nxs migrate. Remove only with nxs migrate --undo.
format = 1
space = "sp-0123"
run = "run-4567"
migrated_at = "2026-11-20T21:00:00Z"
by = "nxs 2.0.0"

[header]
user_version = 9
application_id = 4
"#;

    #[test]
    fn a_directory_without_a_marker_has_not_moved() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Moved::read(dir.path()), Ok(None));
    }

    #[test]
    fn the_marker_of_rfc_0008_is_read_with_its_header() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(MARKER_FILE), MARKER).unwrap();
        let moved = Moved::read(dir.path()).unwrap().expect("a marker");
        assert_eq!(moved.space, "sp-0123");
        assert_eq!(moved.run, "run-4567");
        assert_eq!(moved.migrated_at, "2026-11-20T21:00:00Z");
        assert_eq!(moved.by, "nxs 2.0.0");
        assert_eq!(
            moved.header,
            Some(Header {
                user_version: 9,
                application_id: 4
            })
        );
    }

    #[test]
    fn the_notice_says_that_it_moved_where_to_and_how_to_undo_it() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(MARKER_FILE), MARKER).unwrap();
        let notice = Moved::read(dir.path()).unwrap().unwrap().notice();
        assert!(notice.contains("moved to NoCentralDB"), "{notice}");
        assert!(notice.contains("sp-0123"), "{notice}");
        assert!(notice.contains("nxs migrate --undo"), "{notice}");
        assert!(notice.contains("read-only"), "{notice}");
    }

    #[test]
    fn a_marker_this_release_cannot_read_is_an_error_not_an_unmoved_workspace() {
        let dir = tempfile::tempdir().unwrap();
        std::fs::write(dir.path().join(MARKER_FILE), "format = 1\n").unwrap();
        let err = Moved::read(dir.path()).unwrap_err();
        assert!(err.contains("cannot read it"), "{err}");

        std::fs::write(
            dir.path().join(MARKER_FILE),
            "format = 2\nspace = \"sp-0123\"\n",
        )
        .unwrap();
        let err = Moved::read(dir.path()).unwrap_err();
        assert!(err.contains("format 2"), "{err}");
    }
}

#[cfg(test)]
mod refused_writes {
    use super::*;
    use crate::error::{ErrorKind, NxfError};

    #[test]
    fn a_refused_write_becomes_the_commands_ordinary_error() {
        let err = refused_writes_as_errors::<()>(|| {
            std::panic::panic_any(WriteRefused("this write was not made".into()))
        })
        .unwrap_err();
        assert_eq!(err.kind, ErrorKind::Conflict);
        assert_eq!(err.msg, "this write was not made");
    }

    #[test]
    fn any_other_panic_carries_on_unwinding() {
        let caught =
            std::panic::catch_unwind(|| refused_writes_as_errors::<()>(|| panic!("a bug")))
                .unwrap_err();
        assert_eq!(caught.downcast_ref::<&str>(), Some(&"a bug"));
    }

    #[test]
    fn a_command_that_returns_is_left_alone() {
        assert_eq!(
            refused_writes_as_errors(|| Ok::<_, NxfError>(7)).unwrap(),
            7
        );
    }
}

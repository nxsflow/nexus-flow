//! The curated release notes `nxs` carries (NXS-415): `release-notes/X.Y.Z.md`, one file per
//! version from its first beta to its stable (NXS-359), embedded at build time.

use std::fmt;

use serde::Serialize;

/// The version this build of nexus-flow is.
pub const INSTALLED: &str = env!("CARGO_PKG_VERSION");

/// A set of notes files, by their plain version `X.Y.Z`.
#[derive(Debug, Clone, Default)]
pub struct Notes {
    files: Vec<(String, String)>,
}

impl Notes {
    /// The notes embedded in this build.
    pub fn embedded() -> Notes {
        Notes::default()
    }

    /// Notes from `(X.Y.Z, markdown)` pairs.
    pub fn from_files<V: Into<String>, M: Into<String>>(
        files: impl IntoIterator<Item = (V, M)>,
    ) -> Notes {
        Notes {
            files: files
                .into_iter()
                .map(|(v, m)| (v.into(), m.into()))
                .collect(),
        }
    }
}

/// The ring a version is published on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Ring {
    Beta,
    Stable,
}

/// The notes of one version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ReleaseNotes {
    pub version: String,
    pub ring: Ring,
    pub markdown: String,
}

/// Why no notes are printed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ReleaseNotesError {
    /// An alpha has no notes: they start at its version's first beta.
    Alpha { version: String },
    /// No notes are embedded for the version.
    NotFound { version: String },
    /// The text is not `X.Y.Z`, `X.Y.Z-beta.N` or `X.Y.Z-alpha.N`.
    NotAVersion { version: String },
}

impl fmt::Display for ReleaseNotesError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "not built yet: {self:?}")
    }
}

impl std::error::Error for ReleaseNotesError {}

/// The notes of `version` in `notes`.
pub fn lookup(_notes: &Notes, version: &str) -> Result<ReleaseNotes, ReleaseNotesError> {
    Err(ReleaseNotesError::NotFound {
        version: version.to_owned(),
    })
}

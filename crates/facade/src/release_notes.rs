//! The curated release notes `nxs` carries (NXS-415): `release-notes/X.Y.Z.md`, one file per
//! version from its first beta to its stable (NXS-359), embedded at build time by `build.rs`.
//!
//! A stable `X.Y.Z` and every beta `X.Y.Z-beta.N` read the file `X.Y.Z.md`; an alpha has none,
//! since notes start at a version's first beta.

use std::fmt;

use serde::Serialize;

/// `(X.Y.Z, text)` for every `release-notes/X.Y.Z.md`, written by `build.rs`.
const EMBEDDED: &[(&str, &str)] = include!(concat!(env!("OUT_DIR"), "/release_notes.rs"));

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
        Notes::from_files(EMBEDDED.iter().copied())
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
        match self {
            ReleaseNotesError::Alpha { version } => write!(
                f,
                "{version} is an alpha, and an alpha has no release notes: they start at the first beta"
            ),
            ReleaseNotesError::NotFound { version } => {
                write!(f, "no release notes for {version} are embedded in this build")
            }
            ReleaseNotesError::NotAVersion { version } => write!(
                f,
                "{version:?} is not a version: expected X.Y.Z, X.Y.Z-beta.N or X.Y.Z-alpha.N"
            ),
        }
    }
}

impl std::error::Error for ReleaseNotesError {}

/// The notes of `version` in `notes`.
pub fn lookup(notes: &Notes, version: &str) -> Result<ReleaseNotes, ReleaseNotesError> {
    let owned = || version.to_owned();
    let (plain, stage) = match version.split_once('-') {
        None => (version, None),
        Some((plain, stage)) => (plain, Some(stage)),
    };
    let numeric = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    if plain.split('.').count() != 3 || !plain.split('.').all(numeric) {
        return Err(ReleaseNotesError::NotAVersion { version: owned() });
    }
    let ring = match stage.map(|s| s.split_once('.')) {
        None => Ring::Stable,
        Some(Some(("beta", n))) if numeric(n) => Ring::Beta,
        Some(Some(("alpha", n))) if numeric(n) => {
            return Err(ReleaseNotesError::Alpha { version: owned() })
        }
        Some(_) => return Err(ReleaseNotesError::NotAVersion { version: owned() }),
    };
    notes
        .files
        .iter()
        .find(|(v, _)| v == plain)
        .map(|(_, markdown)| ReleaseNotes {
            version: owned(),
            ring,
            markdown: markdown.clone(),
        })
        .ok_or(ReleaseNotesError::NotFound { version: owned() })
}

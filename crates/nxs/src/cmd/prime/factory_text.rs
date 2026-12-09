//! The genesis and goals parts of `nxs prime` (RFC 0003, "`nxs prime`", "The genesis", "The
//! goals"; NXS-348): the role file's `prime` block chooses each with `full` or `pointer`.
//! `genesis` prints `factory/GENESIS.md`: `{mode: "full", path, text}`, with `text` the file's
//! content unchanged or `null` when the file is missing from the working tree, which is not an
//! error; or `{mode: "pointer", path}`. `goals` prints the same for `factory/GOALS.md` with
//! `source: "goals_md"` after `mode`: until `nxs goal list` exists, that file is the goals' only
//! source. `nxs prime` reads the files at the repository's root, the nearest folder upward that
//! holds `nexus-flow.toml`, where the engine reads the role file, and parses nothing in them.
//!
//! In Markdown each part stands under an H1, "# Genesis" or "# Goals in focus": the text as it
//! is, or a line naming the file to read, or a line saying it is not in the working tree. The
//! screen shows the same under the heading without `#`, the lines dimmed and without backticks.

use std::fs;
use std::path::{Path, PathBuf};

use nexus_flow_facade::PrimeMode;
use serde::Serialize;

use crate::output::Style;

/// The file whose folder is the repository's root (RFC 0001).
const CONFIG: &str = "nexus-flow.toml";

/// The genesis or goals part.
#[derive(Debug, Serialize)]
pub struct FactoryText {
    /// "Genesis" or "Goals in focus"; not in JSON.
    #[serde(skip)]
    heading: &'static str,
    /// `full` or `pointer`.
    mode: &'static str,
    /// Where the goals come from: `goals_md`; absent for the genesis.
    #[serde(skip_serializing_if = "Option::is_none")]
    source: Option<&'static str>,
    /// The file, relative to the repository's root.
    path: &'static str,
    /// With `full`, the file's text, or `null` when it is missing; absent with `pointer`.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Option<String>>,
}

impl FactoryText {
    /// The genesis part for the repository `dir` is in.
    pub fn genesis(dir: &Path, mode: PrimeMode) -> FactoryText {
        FactoryText::read(dir, mode, "Genesis", None, "factory/GENESIS.md")
    }

    /// The goals part for the repository `dir` is in, from `factory/GOALS.md`.
    pub fn goals(dir: &Path, mode: PrimeMode) -> FactoryText {
        FactoryText::read(
            dir,
            mode,
            "Goals in focus",
            Some("goals_md"),
            "factory/GOALS.md",
        )
    }

    fn read(
        dir: &Path,
        mode: PrimeMode,
        heading: &'static str,
        source: Option<&'static str>,
        path: &'static str,
    ) -> FactoryText {
        let (mode, text) = match mode {
            PrimeMode::Full => ("full", Some(fs::read_to_string(root(dir).join(path)).ok())),
            PrimeMode::Pointer => ("pointer", None),
        };
        FactoryText {
            heading,
            mode,
            source,
            path,
            text,
        }
    }

    /// The part in Markdown, under its H1.
    pub fn markdown(&self) -> String {
        let body = match &self.text {
            Some(Some(text)) => ended(text),
            Some(None) => format!("`{}` is not in the working tree.\n", self.path),
            None => format!("Read `{}`.\n", self.path),
        };
        format!("# {}\n\n{body}", self.heading)
    }

    /// The part for a person: the heading, then the text, or its line dimmed.
    pub fn pretty(&self, style: &Style) -> String {
        let body = match &self.text {
            Some(Some(text)) => ended(text),
            Some(None) => format!(
                "{}\n",
                style.dim(&format!("{} is not in the working tree.", self.path))
            ),
            None => format!("{}\n", style.dim(&format!("Read {}.", self.path))),
        };
        format!("{}\n{body}", self.heading)
    }
}

/// `text` with a line end at its end.
fn ended(text: &str) -> String {
    if text.is_empty() || text.ends_with('\n') {
        text.to_owned()
    } else {
        format!("{text}\n")
    }
}

/// The repository's root for `dir`: the nearest folder, `dir` or an ancestor, that holds
/// `nexus-flow.toml`, else `dir`.
fn root(dir: &Path) -> PathBuf {
    dir.ancestors()
        .find(|folder| folder.join(CONFIG).is_file())
        .unwrap_or(dir)
        .to_path_buf()
}

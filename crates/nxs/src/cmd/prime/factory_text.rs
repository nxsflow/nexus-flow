//! The text parts of `nxs prime` (RFC 0013, "`nxs prime`"; RFC 0003, "The genesis", "The
//! goals"): FACTORY, CONFIG, GENESIS and the goals, each as the role's `prime` block chooses it
//! with `full`, `outline` or `pointer`. A text's outline is its headings of levels 1 to 3, each
//! with the first sentence under it, then a line naming where the full text is.
//!
//! In JSON each is `{mode, source, path?, version?, text?}`: `source` is `factory_space`,
//! `repository_space` (GENESIS before it moves) or `files`; `path` names the file, only for
//! `files`; `version` is the text's, computed alike from either source; `text`, only with `full`
//! or `outline`, is the text as it stands, or `null` when its source holds none, which is not an
//! error. The goals carry no version: from the spaces they are records, not one text.
//!
//! **The goals.** Read from the files, they are `factory/GOALS.md`, outlined as any text. Read
//! from the spaces, they are the
//! goals `nxs goal list` gives: `full` prints each goal in focus with its description and
//! `reachedWhen`, then every other one as one line; `outline` prints the goals in focus as one
//! line each.
//!
//! In Markdown each part stands under an H1, "# Factory", "# Config", "# Genesis" or "# Goals":
//! the text as it is, or a line naming where to read it, or a line saying its source holds none.
//! The screen shows the same under the heading without `#`, the lines dimmed and without
//! backticks.

use std::fs;
use std::path::{Path, PathBuf};

use nexus_flow_facade::{outline, render_outline, Goal, GoalStatus, PrimeMode, Rule, RuleSource};
use serde::Serialize;

use crate::output::Style;

/// The file whose folder is the repository's root (RFC 0001).
const CONFIG: &str = "nexus-flow.toml";

/// The file the goals are read from, until the switch.
const GOALS: &str = "factory/GOALS.md";

/// What a part is printed from, kept so the budget can print it in a lower mode.
#[derive(Debug, Clone)]
enum Material {
    /// A text, `None` when its source holds none.
    Text(Option<String>),
    /// The goals from the spaces.
    Goals(Vec<Goal>),
}

/// A text part.
#[derive(Debug, Serialize)]
pub struct FactoryText {
    /// "Factory", "Config", "Genesis" or "Goals"; not in JSON.
    #[serde(skip)]
    heading: &'static str,
    /// Where the full text is, as a clause: "Read `factory/GENESIS.md`", "Run `nxs factory show
    /// genesis`"; not in JSON.
    #[serde(skip)]
    command: String,
    /// What the part says when its source holds no text; not in JSON.
    #[serde(skip)]
    absent: String,
    /// What the part is printed from; not in JSON.
    #[serde(skip)]
    material: Material,
    /// `full`, `outline` or `pointer`.
    mode: &'static str,
    /// `factory_space`, `repository_space` or `files`.
    source: &'static str,
    /// The file, relative to the repository's root; only for `files`.
    #[serde(skip_serializing_if = "Option::is_none")]
    path: Option<&'static str>,
    /// The text's version; absent without a text, and for the goals.
    #[serde(skip_serializing_if = "Option::is_none")]
    version: Option<String>,
    /// With `full` or `outline`, the text, or `null` when its source holds none.
    #[serde(skip_serializing_if = "Option::is_none")]
    text: Option<Option<String>>,
}

impl FactoryText {
    /// FACTORY, CONFIG or GENESIS, `target` as `nxs factory show` names it, from `rule`.
    pub fn rule(heading: &'static str, target: &str, rule: &Rule, mode: PrimeMode) -> FactoryText {
        let (command, absent) = match (rule.source, rule.path) {
            (_, Some(path)) => (
                format!("Read `{path}`"),
                format!("`{path}` is not in the working tree."),
            ),
            (RuleSource::RepositorySpace, None) => (
                "GENESIS is in the repository space until it moves; `genesis: full` in the role's `prime` block prints it".to_owned(),
                "The repository space holds no GENESIS.".to_owned(),
            ),
            (RuleSource::AdHocCopy, None) => (
                format!("Run `nxs factory show {target}`"),
                format!("The ad-hoc space holds no copy of {target}."),
            ),
            (_, None) => (
                format!("Run `nxs factory show {target}`"),
                format!("The factory space holds no {target}."),
            ),
        };
        FactoryText {
            heading,
            command,
            absent,
            material: Material::Text(rule.markdown.clone()),
            mode: "full",
            source: rule.source.as_str(),
            path: rule.path,
            version: rule.version.clone(),
            text: None,
        }
        .in_mode(mode)
    }

    /// The goals for the repository `dir` is in, from `factory/GOALS.md`.
    pub fn goals_file(dir: &Path, mode: PrimeMode) -> FactoryText {
        FactoryText {
            heading: "Goals",
            command: format!("Read `{GOALS}`"),
            absent: format!("`{GOALS}` is not in the working tree."),
            material: Material::Text(fs::read_to_string(root(dir).join(GOALS)).ok()),
            mode: "full",
            source: RuleSource::Files.as_str(),
            path: Some(GOALS),
            version: None,
            text: None,
        }
        .in_mode(mode)
    }

    /// The goals from the spaces, `goals` as `nxs goal list` gives them.
    pub fn goals_space(goals: &[Goal], mode: PrimeMode) -> FactoryText {
        FactoryText {
            heading: "Goals",
            command: "Run `nxs goal list`".to_owned(),
            absent: String::new(),
            material: Material::Goals(goals.to_vec()),
            mode: "full",
            source: RuleSource::FactorySpace.as_str(),
            path: None,
            version: None,
            text: None,
        }
        .in_mode(mode)
    }

    /// The part printed in `mode`, from what it is printed from.
    pub fn in_mode(mut self, mode: PrimeMode) -> FactoryText {
        let (name, text) = match (&self.material, mode) {
            (_, PrimeMode::Pointer) => ("pointer", None),
            (Material::Text(text), PrimeMode::Full) => ("full", Some(text.clone())),
            (Material::Text(text), PrimeMode::Outline) => (
                "outline",
                Some(text.as_deref().map(|text| {
                    let entries = render_outline(&outline(text));
                    let gap = if entries.is_empty() { "" } else { "\n" };
                    format!("{entries}{gap}{} for the full text.\n", self.command)
                })),
            ),
            (Material::Goals(goals), PrimeMode::Full) => ("full", Some(Some(full_goals(goals)))),
            (Material::Goals(goals), PrimeMode::Outline) => {
                ("outline", Some(Some(outlined_goals(goals))))
            }
        };
        self.mode = name;
        self.text = text;
        self
    }

    /// The mode it is printed in.
    pub fn mode(&self) -> PrimeMode {
        match self.mode {
            "full" => PrimeMode::Full,
            "outline" => PrimeMode::Outline,
            _ => PrimeMode::Pointer,
        }
    }

    /// Where the full text is, as the budget's report says it: "`factory/GENESIS.md` holds the
    /// full text", "`nxs factory show genesis` prints the full text".
    pub fn full_at(&self) -> String {
        match (self.path, self.command.strip_prefix("Run ")) {
            (Some(path), _) => format!("`{path}` holds the full text"),
            (None, Some(run)) => format!("{run} prints the full text"),
            (None, None) => self.command.clone(),
        }
    }

    /// The part in Markdown, under its H1.
    pub fn markdown(&self) -> String {
        let body = match &self.text {
            Some(Some(text)) => ended(text),
            Some(None) => format!("{}\n", self.absent),
            None => format!("{}.\n", self.command),
        };
        format!("# {}\n\n{body}", self.heading)
    }

    /// The part for a person: the heading, then the text, or its line dimmed.
    pub fn pretty(&self, style: &Style) -> String {
        let line = |text: &str| format!("{}\n", style.dim(&text.replace('`', "")));
        let body = match &self.text {
            Some(Some(text)) => ended(text),
            Some(None) => line(&self.absent),
            None => line(&format!("{}.", self.command)),
        };
        format!("{}\n{body}", self.heading)
    }
}

/// Each goal in focus with its description and `reachedWhen`, then every other goal as one line.
fn full_goals(goals: &[Goal]) -> String {
    let (focus, other): (Vec<&Goal>, Vec<&Goal>) =
        goals.iter().partition(|g| g.status == GoalStatus::Focus);
    let mut text = String::new();
    if focus.is_empty() {
        text.push_str("No goal is in focus.\n");
    }
    for goal in &focus {
        text.push_str(&format!("## {} · {}\n\n", goal.key, goal.title));
        if let Some(description) = &goal.description {
            text.push_str(&ended(description));
            text.push('\n');
        }
        if let Some(reached) = &goal.reached_when {
            text.push_str(&format!("Reached when: {}", ended(reached)));
            text.push('\n');
        }
    }
    if !other.is_empty() {
        text.push_str("## Not in focus\n\n");
        for goal in other {
            text.push_str(&format!(
                "- {} · {} ({})\n",
                goal.key, goal.title, goal.status
            ));
        }
    }
    text.trim_end_matches('\n').to_owned() + "\n"
}

/// The goals in focus, one line each.
fn outlined_goals(goals: &[Goal]) -> String {
    let lines: String = goals
        .iter()
        .filter(|g| g.status == GoalStatus::Focus)
        .map(|g| format!("- {} · {}\n", g.key, g.title))
        .collect();
    if lines.is_empty() {
        "No goal is in focus.\n".to_owned()
    } else {
        lines + "\n`nxs goal show <goal>` prints one in full.\n"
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

#[cfg(test)]
mod tests {
    use super::*;

    fn plain() -> Style {
        Style {
            color: false,
            width: 80,
            verbose: false,
            now: 0,
        }
    }

    fn genesis(markdown: Option<&str>, mode: PrimeMode) -> FactoryText {
        let rule = Rule {
            source: RuleSource::Files,
            path: Some("factory/GENESIS.md"),
            markdown: markdown.map(str::to_owned),
            version: None,
        };
        FactoryText::rule("Genesis", "genesis", &rule, mode)
    }

    #[test]
    fn the_screen_shows_the_heading_then_the_text_the_pointer_or_the_missing_line() {
        assert_eq!(
            genesis(Some("# GENESIS.md\n\nWhat we build."), PrimeMode::Full).pretty(&plain()),
            "Genesis\n# GENESIS.md\n\nWhat we build.\n"
        );
        assert_eq!(
            genesis(Some("# GENESIS.md\n"), PrimeMode::Pointer).pretty(&plain()),
            "Genesis\nRead factory/GENESIS.md.\n"
        );
        assert_eq!(
            genesis(None, PrimeMode::Full).pretty(&plain()),
            "Genesis\nfactory/GENESIS.md is not in the working tree.\n"
        );
    }

    #[test]
    fn a_text_of_the_factory_space_points_at_nxs_factory_show() {
        let rule = Rule {
            source: RuleSource::FactorySpace,
            path: None,
            markdown: None,
            version: None,
        };
        assert_eq!(
            FactoryText::rule("Config", "config", &rule, PrimeMode::Pointer).markdown(),
            "# Config\n\nRun `nxs factory show config`.\n"
        );
        assert_eq!(
            FactoryText::rule("Config", "config", &rule, PrimeMode::Full).markdown(),
            "# Config\n\nThe factory space holds no config.\n"
        );
    }

    #[test]
    fn the_root_is_the_nearest_folder_with_nexus_flow_toml() {
        let base = std::env::temp_dir().join(format!("nxs-prime-root-{}", std::process::id()));
        let inner = base.join("repo/crates/nxs");
        fs::create_dir_all(&inner).unwrap();
        fs::write(base.join("repo").join(CONFIG), "format = 1\n").unwrap();
        let found = root(&inner);
        let none = root(&base);
        fs::remove_dir_all(&base).unwrap();

        assert_eq!(found, base.join("repo"));
        assert_eq!(none, base, "the folder itself where none holds the file");
    }
}

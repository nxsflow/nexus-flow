//! Change fragments (`changes/<slug>.md`), English only (NXS-357; decision "fragments and release
//! notes are English only", NXS-350). `changes/README.md` is the contributor's guide; this module
//! is the schema it describes, parsed into a [`Fragment`] the release notes (NXS-359) can reuse.
//!
//! ```text
//! ---
//! type: fix                    # breaking | feature | fix | deprecation | security | internal
//! tickets: [NXS-317]           # required, at least one
//! introduced: cycle            # fix only, and required there: `cycle` or the newest release with the bug
//! facade: none                 # optional; required when the PR touches a consumed surface
//! ---
//! One summary: what changed, for the reader of the release notes.
//!
//! ## Symptom
//! ...
//! ```
//!
//! Each type requires its sections ([`Kind::required_sections`]) and allows no other.

use anyhow::{bail, Context, Result};

/// The `type:` of a fragment.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Breaking,
    Feature,
    Fix,
    Deprecation,
    Security,
    Internal,
}

const KINDS: [Kind; 6] = [
    Kind::Breaking,
    Kind::Feature,
    Kind::Fix,
    Kind::Deprecation,
    Kind::Security,
    Kind::Internal,
];

impl Kind {
    pub fn parse(s: &str) -> Result<Self> {
        let s = s.trim();
        KINDS
            .into_iter()
            .find(|k| k.as_str() == s)
            .with_context(|| {
                format!(
                    "invalid type {s:?} (expected breaking|feature|fix|deprecation|security|internal)"
                )
            })
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Kind::Breaking => "breaking",
            Kind::Feature => "feature",
            Kind::Fix => "fix",
            Kind::Deprecation => "deprecation",
            Kind::Security => "security",
            Kind::Internal => "internal",
        }
    }

    /// The sections a fragment of this type must carry, in the order they are written. They are
    /// also the only sections it may carry.
    pub fn required_sections(self) -> &'static [Section] {
        match self {
            Kind::Feature => &[Section::Problem, Section::Use],
            Kind::Breaking => &[Section::Problem, Section::Use, Section::Migration],
            Kind::Fix => &[
                Section::Symptom,
                Section::When,
                Section::Cause,
                Section::Fix,
            ],
            Kind::Deprecation | Kind::Security | Kind::Internal => &[],
        }
    }
}

/// A `## <heading>` section of a fragment's body.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Section {
    Problem,
    Use,
    Migration,
    Symptom,
    When,
    Cause,
    Fix,
}

const SECTIONS: [Section; 7] = [
    Section::Problem,
    Section::Use,
    Section::Migration,
    Section::Symptom,
    Section::When,
    Section::Cause,
    Section::Fix,
];

impl Section {
    pub fn heading(self) -> &'static str {
        match self {
            Section::Problem => "Problem",
            Section::Use => "Use",
            Section::Migration => "Migration",
            Section::Symptom => "Symptom",
            Section::When => "When",
            Section::Cause => "Cause",
            Section::Fix => "Fix",
        }
    }
}

/// Whether a release carried the bug a `fix` removes: `cycle` when none did, or the newest
/// released version that shipped it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Introduced {
    Cycle,
    Version(String),
}

impl Introduced {
    pub fn parse(s: &str) -> Result<Self> {
        let s = s.trim();
        if s == "cycle" {
            return Ok(Introduced::Cycle);
        }
        if is_version(s) {
            return Ok(Introduced::Version(s.to_string()));
        }
        bail!("invalid introduced {s:?} (expected `cycle` or a released version such as 0.224.0)")
    }
}

/// `X.Y.Z` or `X.Y.Z-<pre>`, the pre-release made of dot-separated alphanumerics.
fn is_version(s: &str) -> bool {
    let (core, pre) = match s.split_once('-') {
        Some((core, pre)) => (core, Some(pre)),
        None => (s, None),
    };
    let numeric = |p: &str| !p.is_empty() && p.bytes().all(|b| b.is_ascii_digit());
    let parts: Vec<&str> = core.split('.').collect();
    parts.len() == 3
        && parts.iter().all(|p| numeric(p))
        && pre.is_none_or(|pre| {
            pre.split('.')
                .all(|id| !id.is_empty() && id.bytes().all(|b| b.is_ascii_alphanumeric()))
        })
}

/// The `facade:` verdict: what the change does to the consumed library surfaces.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Facade {
    /// Checked: the consumed contract does not move.
    None,
    /// The API moved and stayed backward-compatible.
    Changed,
    /// A backward-incompatible change, a behavioural one included.
    Breaking,
}

impl Facade {
    fn parse(s: &str) -> Result<Self> {
        Ok(match s.trim() {
            "none" => Facade::None,
            "changed" => Facade::Changed,
            "breaking" => Facade::Breaking,
            other => bail!("invalid facade {other:?} (expected none|changed|breaking)"),
        })
    }
}

/// A parsed fragment.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Fragment {
    pub kind: Kind,
    /// The tickets, as written: `NXS-<n>`, and older `NEX-<n>` or nxf ids.
    pub tickets: Vec<String>,
    /// `Some` exactly for a `fix`.
    pub introduced: Option<Introduced>,
    pub facade: Option<Facade>,
    /// The text before the first section.
    pub summary: String,
    /// The sections in the order written; exactly [`Kind::required_sections`].
    pub sections: Vec<(Section, String)>,
}

impl Fragment {
    /// The body of `wanted`, when the fragment has that section. The release notes (NXS-359)
    /// read the sections through it.
    #[allow(dead_code)]
    pub fn section(&self, wanted: Section) -> Option<&str> {
        self.sections
            .iter()
            .find(|(s, _)| *s == wanted)
            .map(|(_, body)| body.as_str())
    }
}

/// Parse one fragment and check it against the schema.
pub fn parse(text: &str) -> Result<Fragment> {
    let mut lines = text.lines().skip_while(|l| l.trim().is_empty());
    if lines.next().map(str::trim) != Some("---") {
        bail!("fragment missing frontmatter (it must start with a `---` line)");
    }

    let (mut kind, mut tickets, mut introduced, mut facade) = (None, None, None, None);
    loop {
        let line = lines
            .next()
            .context("fragment frontmatter not closed with `---`")?;
        let line = line.trim();
        if line == "---" {
            break;
        }
        if line.is_empty() {
            continue;
        }
        let (key, value) = line
            .split_once(':')
            .with_context(|| format!("frontmatter line {line:?} is not `key: value`"))?;
        let value = strip_comment(value);
        match key.trim() {
            "type" => kind = Some(Kind::parse(value)?),
            "tickets" => tickets = Some(parse_tickets(value)?),
            "introduced" => introduced = Some(Introduced::parse(value)?),
            "facade" => facade = Some(Facade::parse(value)?),
            other => bail!(
                "unknown frontmatter key `{other}` (expected type, tickets, introduced, facade)"
            ),
        }
    }
    let kind = kind.context("fragment frontmatter missing `type`")?;
    let tickets = tickets.context("fragment frontmatter missing `tickets`")?;
    match (kind, &introduced) {
        (Kind::Fix, None) => {
            bail!("a fix needs `introduced`: `cycle`, or the released version that shipped the bug")
        }
        (Kind::Fix, Some(_)) | (_, None) => {}
        (other, Some(_)) => bail!(
            "`introduced` belongs to a fix only, and this fragment is a {}",
            other.as_str()
        ),
    }

    let mut summary = Vec::new();
    let mut sections: Vec<(Section, Vec<&str>)> = Vec::new();
    for line in lines {
        let trimmed = line.trim();
        if matches!(trimmed, "[en]" | "[de]") || trimmed.starts_with("[migration.") {
            bail!(
                "`{trimmed}` is the old bilingual format; fragments are English only, with \
                 `## <section>` headings (see changes/README.md)"
            );
        }
        if let Some(heading) = trimmed.strip_prefix("## ") {
            let heading = heading.trim();
            let section = SECTIONS
                .into_iter()
                .find(|s| s.heading() == heading)
                .with_context(|| format!("unknown section `## {heading}`"))?;
            if !kind.required_sections().contains(&section) {
                bail!(
                    "a {} has no section `## {heading}`; it has {}",
                    kind.as_str(),
                    list_sections(kind)
                );
            }
            if sections.iter().any(|(s, _)| *s == section) {
                bail!("section `## {heading}` is written twice");
            }
            sections.push((section, Vec::new()));
        } else if let Some((_, body)) = sections.last_mut() {
            body.push(line);
        } else {
            summary.push(line);
        }
    }

    let summary = summary.join("\n").trim().to_string();
    if summary.is_empty() {
        bail!("fragment has no summary: write what changed before the first section");
    }
    let sections: Vec<(Section, String)> = sections
        .into_iter()
        .map(|(s, body)| (s, body.join("\n").trim().to_string()))
        .collect();
    for &required in kind.required_sections() {
        match sections.iter().find(|(s, _)| *s == required) {
            None => bail!(
                "a {} needs the section `## {}` ({})",
                kind.as_str(),
                required.heading(),
                list_sections(kind)
            ),
            Some((_, body)) if body.is_empty() => {
                bail!("section `## {}` is empty", required.heading())
            }
            Some(_) => {}
        }
    }

    Ok(Fragment {
        kind,
        tickets,
        introduced,
        facade,
        summary,
        sections,
    })
}

/// A value without its trailing `# comment`.
fn strip_comment(value: &str) -> &str {
    value.split_once(" #").map_or(value, |(v, _)| v).trim()
}

/// `[NXS-1, NXS-2]`: at least one key, none empty.
fn parse_tickets(value: &str) -> Result<Vec<String>> {
    let inner = value
        .strip_prefix('[')
        .and_then(|v| v.strip_suffix(']'))
        .with_context(|| {
            format!("`tickets` must be a list such as [NXS-1, NXS-2], not {value:?}")
        })?;
    if inner.trim().is_empty() {
        bail!("`tickets` names no ticket");
    }
    inner
        .split(',')
        .map(|t| match t.trim() {
            "" => bail!("`tickets` has an empty entry"),
            t => Ok(t.to_string()),
        })
        .collect()
}

fn list_sections(kind: Kind) -> String {
    match kind.required_sections() {
        [] => "no sections".to_string(),
        all => all
            .iter()
            .map(|s| format!("`## {}`", s.heading()))
            .collect::<Vec<_>>()
            .join(", "),
    }
}

#[cfg(test)]
#[path = "fragments_tests.rs"]
mod tests;

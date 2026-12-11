//! Changelog engine: the single-source `release-notes.json` feed that drives release bodies,
//! self-update notes and the website changelog. Spec §4.2.
//!
//! Since NXS-357 the PR fragments under `changes/*.md` are English only and belong to
//! [`crate::changes`] and [`crate::fragments`]; `version set` no longer folds them into this
//! feed, and since NXS-360 no workflow promotes an entry in it: a stable is published from its own
//! tag and its notes are `release-notes/X.Y.Z.md`. What stays here is v1's feed as it stands
//! (show, rerender, the migration guide), which the content site and v1's binaries still read.
//!
//! Feed shape (`release-notes.json`, repo root):
//! ```json
//! { "channels": { "alpha": [], "beta": [ {
//!     "version": "0.2.0", "date": "2026-06-10",
//!     "items": [ { "type": "added", "en": "...", "de": "..." } ],
//!     "notes": { "en": "### Added\n- ...", "de": "### Neu\n- ..." }
//! } ], "stable": [] } }
//! ```
//! A channel with no entry inherits from the more-stable ring. EN headings Added/Changed/Fixed/Removed, DE
//! Neu/Geändert/Behoben/Entfernt (TB-12).

use std::fs;
use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use serde::{Deserialize, Serialize};

use crate::version::{parse_plain_semver, semver_components, write_atomic};

// ---------------------------------------------------------------------------------------
// Types
// ---------------------------------------------------------------------------------------

#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum ChangeType {
    Added,
    Changed,
    Fixed,
    Removed,
}

/// Render order + the only valid `type:` values.
const TYPE_ORDER: [ChangeType; 4] = [
    ChangeType::Added,
    ChangeType::Changed,
    ChangeType::Fixed,
    ChangeType::Removed,
];

impl ChangeType {
    fn heading(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (ChangeType::Added, Lang::En) => "Added",
            (ChangeType::Changed, Lang::En) => "Changed",
            (ChangeType::Fixed, Lang::En) => "Fixed",
            (ChangeType::Removed, Lang::En) => "Removed",
            (ChangeType::Added, Lang::De) => "Neu",
            (ChangeType::Changed, Lang::De) => "Geändert",
            (ChangeType::Fixed, Lang::De) => "Behoben",
            (ChangeType::Removed, Lang::De) => "Entfernt",
        }
    }
}

/// Facade-contract impact of a change, a frontmatter flag orthogonal to `type`
/// (nexus-flow-aye.15) — optional in general, but MANDATORY on a PR whose diff touches a consumed
/// library surface (see [`enforce_explicit_facade_verdict`], which is the whole point of the
/// `none` value below). `changed` = the facade public API moved but stayed backward-compatible;
/// `breaking` = a backward-incompatible facade change. By the §4.3 contract a `breaking` facade
/// change may ship ONLY in a minor (the break axis) — `enforce_facade_breaking_axis` fail-closes
/// a patch bump that carries one, the changelog-side mirror of the `cargo-semver-checks` gate
/// (nexus-flow-aye.14).
///
/// [`Unaffected`](FacadeImpact::Unaffected) (`facade: none`) is the third, load-bearing value
/// (`6j6v.gmjd`): "I looked at the consumed surfaces and this change does not move their
/// contract". It exists so that a MISSING marker stops being indistinguishable from a checked
/// one — see [`enforce_explicit_facade_verdict`]. It is an assertion about the PR, not a property
/// of the release, so it never reaches the feed (see [`read_fragments`]).
#[derive(Serialize, Deserialize, Clone, Copy, PartialEq, Eq, Debug)]
#[serde(rename_all = "lowercase")]
pub enum FacadeImpact {
    /// `facade: none` — checked, no contract impact. PR-gate only; never folded into the feed.
    #[serde(rename = "none")]
    Unaffected,
    Changed,
    Breaking,
}

impl FacadeImpact {
    /// The language-neutral, grep-able label rendered in the dedicated feed section.
    fn label(self) -> &'static str {
        match self {
            FacadeImpact::Unaffected => "none",
            FacadeImpact::Changed => "changed",
            FacadeImpact::Breaking => "breaking",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    En,
    De,
}

impl Lang {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "en" => Lang::En,
            "de" => Lang::De,
            other => bail!("invalid language {other:?} (expected en|de)"),
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Channel {
    Alpha,
    Beta,
    Stable,
}

impl Channel {
    pub fn parse(s: &str) -> Result<Self> {
        Ok(match s {
            "alpha" => Channel::Alpha,
            "beta" => Channel::Beta,
            "stable" => Channel::Stable,
            other => bail!("invalid channel {other:?} (expected alpha|beta|stable)"),
        })
    }

    /// Lookup order for `show`: the channel itself, then the more-stable rings it inherits
    /// from when it has no entry of its own.
    fn inherit_chain(self) -> &'static [Channel] {
        match self {
            Channel::Alpha => &[Channel::Alpha, Channel::Beta, Channel::Stable],
            Channel::Beta => &[Channel::Beta, Channel::Stable],
            Channel::Stable => &[Channel::Stable],
        }
    }
}

/// An optional migration note carried by a fragment and retained through the feed: what
/// happens automatically vs manually on upgrade, both languages mandatory.
#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Migration {
    pub en: String,
    pub de: String,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct Item {
    #[serde(rename = "type")]
    pub change_type: ChangeType,
    pub en: String,
    pub de: String,
    /// Optional migration note. Absent in old feeds (`#[serde(default)]`) and omitted from
    /// output when `None`, so existing `release-notes.json` round-trips unchanged.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub migration: Option<Migration>,
    /// Optional facade-contract impact (nexus-flow-aye.15). `None` for a non-facade change;
    /// absent in old feeds and omitted from output when `None`, so existing
    /// `release-notes.json` round-trips unchanged. The machine-readable signal an embedding
    /// consumer (manufakt) decides re-review-vs-fast-track on (spec §4.4).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub facade: Option<FacadeImpact>,
    /// Whether this change is a security fix. Defaults to `false` (absent in old feeds) and is
    /// omitted from output when `false`, so existing `release-notes.json` round-trips unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub security: bool,
    /// Whether this change was beta-only churn that v1's stable aggregate omitted (decision 8a2c).
    /// Defaults to `false` (absent in old feeds) and is omitted from output when `false`, so
    /// existing `release-notes.json` round-trips unchanged.
    #[serde(default, skip_serializing_if = "is_false")]
    pub unreleased: bool,
}

/// `skip_serializing_if` predicate: omit a `bool` field when it is `false`, so the feed only
/// carries the flag when it is set (and old feeds without the field round-trip unchanged).
fn is_false(b: &bool) -> bool {
    !*b
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Notes {
    pub en: String,
    pub de: String,
}

#[derive(Serialize, Deserialize, Clone, Debug)]
pub struct Entry {
    pub version: String,
    pub date: String,
    pub items: Vec<Item>,
    pub notes: Notes,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Channels {
    pub alpha: Vec<Entry>,
    pub beta: Vec<Entry>,
    pub stable: Vec<Entry>,
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Feed {
    pub channels: Channels,
}

// ---------------------------------------------------------------------------------------
// Rendering + feed I/O
// ---------------------------------------------------------------------------------------

/// Render grouped, ordered markdown notes for one language from a flat item list.
fn render_notes(items: &[Item], lang: Lang) -> String {
    let mut blocks = Vec::new();
    for ct in TYPE_ORDER {
        let group: Vec<&Item> = items.iter().filter(|i| i.change_type == ct).collect();
        if group.is_empty() {
            continue;
        }
        let mut block = format!("### {}", ct.heading(lang));
        for item in group {
            let text = match lang {
                Lang::En => &item.en,
                Lang::De => &item.de,
            };
            block.push_str("\n- ");
            block.push_str(text.trim());
        }
        blocks.push(block);
    }
    // Dedicated, machine-distinguishable facade-contract section (nexus-flow-aye.15), appended
    // after the standard groups. The `breaking`/`changed` label is language-neutral + grep-able;
    // the security marker is localized. Items keep their place in the normal type group too —
    // this section is the at-a-glance contract callout an embedding consumer (manufakt) scans.
    if let Some(block) = render_facade_section(items, lang) {
        blocks.push(block);
    }
    blocks.join("\n\n")
}

/// The `### Facade Contract` / `### Facade-Kontrakt` block, or `None` when no item carries a
/// facade flag. Items render in their given (already deterministic) order.
fn render_facade_section(items: &[Item], lang: Lang) -> Option<String> {
    let flagged: Vec<&Item> = items.iter().filter(|i| i.facade.is_some()).collect();
    if flagged.is_empty() {
        return None;
    }
    let heading = match lang {
        Lang::En => "Facade Contract",
        Lang::De => "Facade-Kontrakt",
    };
    let security_tag = match lang {
        Lang::En => "security",
        Lang::De => "Sicherheit",
    };
    let mut block = format!("### {heading}");
    for item in flagged {
        let label = item.facade.expect("filtered to Some").label();
        let text = match lang {
            Lang::En => &item.en,
            Lang::De => &item.de,
        };
        block.push_str(&format!("\n- `{label}` · "));
        if item.security {
            block.push_str(security_tag);
            block.push_str(" · ");
        }
        block.push_str(text.trim());
    }
    Some(block)
}

/// Recompute every entry's stored `notes` from its own `items`, restoring the derivation
/// [`render_notes`] defines. Returns the entries that did not match, newest ring first, as
/// `"<channel> <version>"`.
///
/// WHY THIS EXISTS: `notes` is derived from `items` but **stored**, and nothing recomputes it on
/// read — `show` (and through it the GitHub release body in `release.yml`) serves the stored copy
/// verbatim, while the website's inline entries read `items`. Correcting an item's prose therefore
/// fixes the website and leaves the per-version path shipping the old text. This is the
/// reproducible repair for that: it *re-derives* the rendered copy instead of typing over it.
///
/// With `check_only`, nothing is written — the returned list is the finding.
pub fn rerender(root: &Path, check_only: bool) -> Result<Vec<String>> {
    let mut feed = load_feed(root)?;
    let mut drifted = Vec::new();
    for (channel, entries) in [
        ("stable", &mut feed.channels.stable),
        ("beta", &mut feed.channels.beta),
        ("alpha", &mut feed.channels.alpha),
    ] {
        for entry in entries.iter_mut() {
            let en = render_notes(&entry.items, Lang::En);
            let de = render_notes(&entry.items, Lang::De);
            if entry.notes.en != en || entry.notes.de != de {
                drifted.push(format!("{channel} {}", entry.version));
                entry.notes.en = en;
                entry.notes.de = de;
            }
        }
    }
    if !check_only && !drifted.is_empty() {
        save_feed(root, &feed)?;
    }
    Ok(drifted)
}

/// Load `release-notes.json`, or `Feed::default()` if it does not exist yet. Every entry's
/// version must be plain SemVer — the feed is the single source of truth and may be
/// hand-edited, so a malformed version fails loudly here rather than behaving differently in
/// each downstream code path (sort vs show vs rerender).
fn load_feed(root: &Path) -> Result<Feed> {
    let path = root.join("release-notes.json");
    if !path.exists() {
        return Ok(Feed::default());
    }
    let text = fs::read_to_string(&path).with_context(|| format!("reading {}", path.display()))?;
    let feed: Feed =
        serde_json::from_str(&text).with_context(|| format!("parsing {}", path.display()))?;
    for channel in [
        &feed.channels.alpha,
        &feed.channels.beta,
        &feed.channels.stable,
    ] {
        for entry in channel {
            parse_plain_semver(&entry.version).with_context(|| {
                format!(
                    "{} has entry with non-plain-SemVer version {:?}",
                    path.display(),
                    entry.version
                )
            })?;
        }
    }
    Ok(feed)
}

fn save_feed(root: &Path, feed: &Feed) -> Result<()> {
    let path = root.join("release-notes.json");
    let mut json = serde_json::to_string_pretty(feed).context("serializing feed")?;
    json.push('\n');
    write_atomic(&path, &json)
}

fn channel_list(feed: &Feed, channel: Channel) -> &Vec<Entry> {
    match channel {
        Channel::Alpha => &feed.channels.alpha,
        Channel::Beta => &feed.channels.beta,
        Channel::Stable => &feed.channels.stable,
    }
}

fn notes_for(entry: &Entry, lang: Lang) -> &str {
    match lang {
        Lang::En => &entry.notes.en,
        Lang::De => &entry.notes.de,
    }
}

/// Parsed `(major, minor, patch)` for ordering. Errors on non-plain-SemVer input (including a
/// component out of `u64` range — single validation path, no double-parse, no panic).
fn semver_key(s: &str) -> Result<(u64, u64, u64)> {
    semver_components(s).with_context(|| format!("version {s:?} is not plain SemVer"))
}

// ---------------------------------------------------------------------------------------
// Subcommands
// ---------------------------------------------------------------------------------------

/// `changelog show <v> <channel> <lang>`: render the stored notes for a version, inheriting
/// from the more-stable ring when the channel has no entry of its own.
pub fn show(root: &Path, version: &str, channel: Channel, lang: Lang) -> Result<String> {
    let feed = load_feed(root)?;
    for ring in channel.inherit_chain() {
        if let Some(entry) = channel_list(&feed, *ring)
            .iter()
            .find(|e| e.version == version)
        {
            return Ok(notes_for(entry, lang).to_string());
        }
    }
    bail!("no changelog entry for {version} in channel {channel:?} (nor any more-stable ring)")
}

/// `changelog migration-guide <major> <lang>`: fold every migration note for the given
/// `major` version into a single guide (markdown, one language). Walks the stable ring (the
/// durable, aggregated truth) for entries whose `major` matches, in ascending version order,
/// and emits one `## <version>` block per version that has migration notes, each note as a
/// bullet. Deterministic and ordered; empty string when there are no migration notes.
pub fn migration_guide(root: &Path, major: u64, lang: Lang) -> Result<String> {
    let feed = load_feed(root)?;
    let mut entries: Vec<&Entry> = feed
        .channels
        .stable
        .iter()
        .filter(|e| {
            semver_key(&e.version)
                .map(|(m, _, _)| m == major)
                .unwrap_or(false)
        })
        .collect();
    entries.sort_by_key(|e| semver_key(&e.version).expect("validated by load_feed"));

    let mut blocks = Vec::new();
    for entry in entries {
        let notes: Vec<&Migration> = entry
            .items
            .iter()
            .filter_map(|i| i.migration.as_ref())
            .collect();
        if notes.is_empty() {
            continue;
        }
        let mut block = format!("## {}", entry.version);
        for note in notes {
            let text = match lang {
                Lang::En => &note.en,
                Lang::De => &note.de,
            };
            block.push_str("\n- ");
            block.push_str(text.trim());
        }
        blocks.push(block);
    }
    Ok(blocks.join("\n\n"))
}

/// Today's date as `YYYY-MM-DD` (UTC) from the system clock, with NO override. For a gate whose
/// verdict depends on the date — `deps exceptions` refuses an expired exception — an environment
/// variable that moves the date would be a switch that silences the gate (6j6v.2dn0).
pub fn system_today() -> String {
    let secs = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let (y, m, d) = civil_from_days((secs / 86_400) as i64);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Days-since-Unix-epoch → civil `(year, month, day)` (Howard Hinnant's algorithm). Keeps
/// date formatting dependency-free and deterministic.
fn civil_from_days(days: i64) -> (i64, u32, u32) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = (z - era * 146_097) as u64; // [0, 146096]
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365; // [0, 399]
    let y = yoe as i64 + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); // [0, 365]
    let mp = (5 * doy + 2) / 153; // [0, 11]
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32; // [1, 31]
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; // [1, 12]
    (y + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn write_feed(root: &Path, feed: &Feed) {
        fs::write(
            root.join("release-notes.json"),
            serde_json::to_string_pretty(feed).unwrap(),
        )
        .unwrap();
    }

    /// An entry whose `notes` are rendered from its `items`, as the feed stores them.
    fn build_entry(version: &str, date: &str, items: Vec<Item>) -> Entry {
        let notes = Notes {
            en: render_notes(&items, Lang::En),
            de: render_notes(&items, Lang::De),
        };
        Entry {
            version: version.to_owned(),
            date: date.to_owned(),
            items,
            notes,
        }
    }

    /// A feed whose beta ring holds one entry for `version` with `items`.
    fn seed_beta(root: &Path, version: &str, items: Vec<Item>) {
        let mut feed = Feed::default();
        feed.channels
            .beta
            .push(build_entry(version, "2026-06-10", items));
        write_feed(root, &feed);
    }

    fn entry(version: &str, date: &str, ct: ChangeType, en: &str, de: &str) -> Entry {
        let items = vec![Item {
            change_type: ct,
            en: en.into(),
            de: de.into(),
            migration: None,
            facade: None,
            security: false,
            unreleased: false,
        }];
        let notes = Notes {
            en: render_notes(&items, Lang::En),
            de: render_notes(&items, Lang::De),
        };
        Entry {
            version: version.into(),
            date: date.into(),
            items,
            notes,
        }
    }

    // ---- rendering ----

    #[test]
    fn renders_grouped_headings_in_order() {
        let items = vec![
            Item {
                change_type: ChangeType::Fixed,
                en: "Fixed B".into(),
                de: "B behoben".into(),
                migration: None,
                facade: None,
                security: false,
                unreleased: false,
            },
            Item {
                change_type: ChangeType::Added,
                en: "Added A".into(),
                de: "A neu".into(),
                migration: None,
                facade: None,
                security: false,
                unreleased: false,
            },
        ];
        let en = render_notes(&items, Lang::En);
        assert_eq!(en, "### Added\n- Added A\n\n### Fixed\n- Fixed B");
        let de = render_notes(&items, Lang::De);
        assert_eq!(de, "### Neu\n- A neu\n\n### Behoben\n- B behoben");
    }

    #[test]
    fn renders_dedicated_facade_section_en_de() {
        let items = vec![
            Item {
                change_type: ChangeType::Changed,
                en: "Engine::foo signature changed".into(),
                de: "Signatur von Engine::foo geändert".into(),
                migration: None,
                facade: Some(FacadeImpact::Breaking),
                security: false,
                unreleased: false,
            },
            Item {
                change_type: ChangeType::Fixed,
                en: "Hardened input validation".into(),
                de: "Eingabevalidierung gehärtet".into(),
                migration: None,
                facade: Some(FacadeImpact::Changed),
                security: true,
                unreleased: false,
            },
        ];
        let en = render_notes(&items, Lang::En);
        assert_eq!(
            en,
            "### Changed\n- Engine::foo signature changed\n\n\
             ### Fixed\n- Hardened input validation\n\n\
             ### Facade Contract\n\
             - `breaking` · Engine::foo signature changed\n\
             - `changed` · security · Hardened input validation"
        );
        let de = render_notes(&items, Lang::De);
        assert_eq!(
            de,
            "### Geändert\n- Signatur von Engine::foo geändert\n\n\
             ### Behoben\n- Eingabevalidierung gehärtet\n\n\
             ### Facade-Kontrakt\n\
             - `breaking` · Signatur von Engine::foo geändert\n\
             - `changed` · Sicherheit · Eingabevalidierung gehärtet"
        );
    }

    /// `notes` is defined as a deterministic render of `items` ([`build_entry`]), but it is STORED,
    /// not recomputed on read — `changelog show` (and therefore the GitHub release body) serves the
    /// stored copy verbatim. So a corrected `items[]` with a stale `notes` ships the OLD text while
    /// looking fixed in the feed. Nothing detected that before; `rerender` is the reproducible
    /// repair, and its `--check` mode is the guard.
    #[test]
    fn rerender_check_spots_notes_that_no_longer_match_their_items() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let added = Item {
            change_type: ChangeType::Added,
            en: "Added a thing.".into(),
            de: "Eine Sache hinzugefügt.".into(),
            migration: None,
            facade: None,
            security: false,
            unreleased: false,
        };
        seed_beta(root, "0.1.0", vec![added]);

        // A feed built by `build_entry` is consistent by construction.
        assert!(
            rerender(root, true).unwrap().is_empty(),
            "a freshly built feed is consistent"
        );

        // Correct the item's prose the way a read-through would, leaving `notes` behind.
        let mut feed = load_feed(root).unwrap();
        feed.channels.beta[0].items[0].en = "Corrected English prose.".into();
        save_feed(root, &feed).unwrap();

        let drifted = rerender(root, true).unwrap();
        assert_eq!(
            drifted,
            vec!["beta 0.1.0".to_string()],
            "check names the drifted entry"
        );
        // `--check` must not write.
        assert!(!load_feed(root).unwrap().channels.beta[0]
            .notes
            .en
            .contains("Corrected"));

        // The repair is a pure re-derivation from `items`, and is idempotent.
        assert_eq!(
            rerender(root, false).unwrap(),
            vec!["beta 0.1.0".to_string()]
        );
        let fixed = load_feed(root).unwrap();
        assert!(fixed.channels.beta[0]
            .notes
            .en
            .contains("Corrected English prose."));
        assert_eq!(
            fixed.channels.beta[0].notes.en,
            render_notes(&fixed.channels.beta[0].items, Lang::En)
        );
        assert!(rerender(root, true).unwrap().is_empty(), "idempotent");
    }

    #[test]
    fn render_notes_without_facade_has_no_facade_section() {
        let items = vec![Item {
            change_type: ChangeType::Added,
            en: "A".into(),
            de: "A neu".into(),
            migration: None,
            facade: None,
            security: false,
            unreleased: false,
        }];
        assert!(!render_notes(&items, Lang::En).contains("Facade"));
        assert!(!render_notes(&items, Lang::De).contains("Facade"));
    }

    #[test]
    fn item_without_facade_omits_fields_in_json() {
        // A non-facade, non-security item must serialize without the facade/security keys, so an
        // existing release-notes.json shape is unchanged for ordinary items.
        let item = Item {
            change_type: ChangeType::Added,
            en: "A".into(),
            de: "A-de".into(),
            migration: None,
            facade: None,
            security: false,
            unreleased: false,
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(!json.contains("facade"), "got: {json}");
        assert!(!json.contains("security"), "got: {json}");
    }

    #[test]
    fn old_feed_without_migration_field_deserializes() {
        // Backward compatibility: an existing release-notes.json whose items predate the
        // migration field must still load (`#[serde(default)]`), with migration == None.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        fs::write(
            root.join("release-notes.json"),
            r#"{"channels":{"alpha":[],"beta":[{"version":"0.2.0","date":"2026-01-01","items":[{"type":"added","en":"A","de":"A-de"}],"notes":{"en":"","de":""}}],"stable":[]}}"#,
        )
        .unwrap();
        let feed = load_feed(root).unwrap();
        let item = &feed.channels.beta[0].items[0];
        assert_eq!(item.migration, None);
        // The same backward-compat guarantee for the aye.15 fields: absent → default.
        assert_eq!(item.facade, None);
        assert!(!item.security);
    }

    #[test]
    fn feed_predating_the_unreleased_field_round_trips_byte_identically() {
        // decision 8a2c: the field is purely additive. The committed `release-notes.json` predates
        // it, and every `rerender` rewrites the WHOLE file — so "old entries are
        // unaffected" only holds if load→save is a byte-for-byte identity: the field absent on the
        // way in, absent (not `false`) on the way out. A `contains` check would not state that;
        // equality against a frozen pre-feature sample does. The sample is written in `save_feed`'s
        // own shape (2-space pretty JSON, trailing newline) because that is what is on disk.
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // `r####"…"####`: the rendered notes carry `"###` (a markdown heading right after a JSON
        // quote), which would terminate a raw string delimited by three `#` or fewer.
        let before = r####"{
  "channels": {
    "alpha": [],
    "beta": [
      {
        "version": "0.2.0",
        "date": "2026-02-01",
        "items": [
          {
            "type": "added",
            "en": "A",
            "de": "A-de"
          }
        ],
        "notes": {
          "en": "### Added\n- A",
          "de": "### Neu\n- A"
        }
      }
    ],
    "stable": []
  }
}
"####;
        let path = root.join("release-notes.json");
        fs::write(&path, before).unwrap();

        let feed = load_feed(root).unwrap();
        assert!(
            !feed.channels.beta[0].items[0].unreleased,
            "an absent field reads as false"
        );
        save_feed(root, &feed).unwrap();

        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            before,
            "a feed without the field must come back byte-identical"
        );
    }

    #[test]
    fn item_without_migration_omits_field_in_json() {
        // A None migration must not appear in serialized output (skip_serializing_if), so the
        // feed shape for migration-less items is unchanged from before this feature.
        let item = Item {
            change_type: ChangeType::Added,
            en: "A".into(),
            de: "A-de".into(),
            migration: None,
            facade: None,
            security: false,
            unreleased: false,
        };
        let json = serde_json::to_string(&item).unwrap();
        assert!(!json.contains("migration"), "got: {json}");
    }

    // ---- migration-guide aggregation ----

    /// Build an entry whose single item carries a migration note.
    fn entry_with_migration(version: &str, date: &str, mig_en: &str, mig_de: &str) -> Entry {
        let items = vec![Item {
            change_type: ChangeType::Changed,
            en: "c".into(),
            de: "c-de".into(),
            migration: Some(Migration {
                en: mig_en.into(),
                de: mig_de.into(),
            }),
            facade: None,
            security: false,
            unreleased: false,
        }];
        build_entry(version, date, items)
    }

    #[test]
    fn migration_guide_folds_one_major_ordered() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut feed = Feed::default();
        // Out-of-order insertion; guide must emit ascending by version.
        feed.channels.stable.push(entry_with_migration(
            "1.2.0",
            "2026-03-01",
            "Step C",
            "Schritt C",
        ));
        feed.channels.stable.push(entry_with_migration(
            "1.0.0",
            "2026-01-01",
            "Step A",
            "Schritt A",
        ));
        // A 2.x entry must NOT appear in the 1.x guide.
        feed.channels.stable.push(entry_with_migration(
            "2.0.0",
            "2026-05-01",
            "Step Z",
            "Schritt Z",
        ));
        // A 1.x entry with no migration note is skipped.
        feed.channels
            .stable
            .push(entry("1.1.0", "2026-02-01", ChangeType::Fixed, "f", "f-de"));
        write_feed(root, &feed);

        let en = migration_guide(root, 1, Lang::En).unwrap();
        assert_eq!(en, "## 1.0.0\n- Step A\n\n## 1.2.0\n- Step C");
        let de = migration_guide(root, 1, Lang::De).unwrap();
        assert_eq!(de, "## 1.0.0\n- Schritt A\n\n## 1.2.0\n- Schritt C");
    }

    #[test]
    fn migration_guide_empty_when_no_notes() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut feed = Feed::default();
        feed.channels
            .stable
            .push(entry("1.0.0", "2026-01-01", ChangeType::Added, "a", "a-de"));
        write_feed(root, &feed);
        assert_eq!(migration_guide(root, 1, Lang::En).unwrap(), "");
    }

    #[test]
    fn channel_and_lang_parse_reject_unknown() {
        assert!(Channel::parse("beta").is_ok());
        assert!(Lang::parse("de").is_ok());
        assert!(Channel::parse("nightly").is_err());
        assert!(Channel::parse("").is_err());
        assert!(Lang::parse("fr").is_err());
        assert!(Lang::parse("EN").is_err());
    }

    #[test]
    fn load_feed_rejects_non_plain_semver_entry() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        // A hand-edited feed with a channel suffix must fail loudly on load, so every code
        // path (sort, show, rerender) sees the same strict policy.
        fs::write(
            root.join("release-notes.json"),
            r#"{"channels":{"alpha":[],"beta":[{"version":"0.2.0-rc1","date":"2026-01-01","items":[],"notes":{"en":"","de":""}}],"stable":[]}}"#,
        )
        .unwrap();
        assert!(load_feed(root).is_err());
    }

    // ---- show / inheritance ----

    #[test]
    fn show_renders_channel_entry() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut feed = Feed::default();
        feed.channels
            .beta
            .push(entry("0.2.0", "2026-06-10", ChangeType::Added, "A", "A-de"));
        write_feed(root, &feed);
        let out = show(root, "0.2.0", Channel::Beta, Lang::En).unwrap();
        assert_eq!(out, "### Added\n- A");
    }

    #[test]
    fn show_inherits_from_more_stable_ring() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        let mut feed = Feed::default();
        // Only stable has the entry; beta should inherit it.
        feed.channels
            .stable
            .push(entry("0.2.0", "2026-06-10", ChangeType::Fixed, "F", "F-de"));
        write_feed(root, &feed);
        let out = show(root, "0.2.0", Channel::Beta, Lang::De).unwrap();
        assert_eq!(out, "### Behoben\n- F-de");
    }

    #[test]
    fn show_errors_when_version_absent() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        write_feed(root, &Feed::default());
        assert!(show(root, "9.9.9", Channel::Beta, Lang::En).is_err());
    }

    // ---- today / env override ----
}

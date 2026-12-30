//! The texts of a factory space (RFC 0013, "The factory texts"): a part's `factoryText`, found by
//! its part; GENESIS's `genesisText`; and a role's `factoryRole`, found by its name. For each, the
//! object created first is the text, ties broken by the smaller object id, and a deleted object is
//! none. A role exists while its record is not retired. A text is read as Markdown: a role's with
//! its `prime` block as front matter before its body, GENESIS's with the mark of the rules as the
//! file writes it.

use std::fmt;

use nocentraldb::{Object, RichText, Space, Value};

use super::guard::{PARTS, TEXT};
use super::version;
use crate::genesis_text::mark::{is_mark, out_of_space};
use crate::members::role_file::is_frame_role;
use crate::opened::Opened;

/// The collection of a factory space's roles.
pub const ROLE: &str = "factoryRole";

/// The collection of GENESIS.
pub const GENESIS: &str = "genesisText";

/// What a text is: one of the parts, GENESIS, or a role by its name, written as a proposal's
/// `target` writes it (`config`, `genesis`, `role:coder`).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub enum Target {
    /// One of the parts a `factoryText` holds.
    Part(&'static str),
    /// GENESIS.
    Genesis,
    /// The role of this name.
    Role(String),
}

impl Target {
    /// `target` as a proposal's `target` writes it; `None` for anything else.
    pub fn parse(target: &str) -> Option<Target> {
        if target == "genesis" {
            return Some(Target::Genesis);
        }
        if let Some(name) = target.strip_prefix("role:") {
            return valid_role(name).then(|| Target::Role(name.to_owned()));
        }
        PARTS
            .iter()
            .find(|p| **p == target)
            .map(|p| Target::Part(p))
    }
}

impl Target {
    /// The file that holds the text in a `factory/` folder, relative to it (RFC 0013, "Where each
    /// part goes"): `FACTORY.md`, `CONFIG.md`, `status-note.md`, the merge gate's three files,
    /// `GENESIS.md`, and `roles/<name>.md`.
    pub fn file(&self) -> String {
        match self {
            Target::Part("factory") => "FACTORY.md".to_owned(),
            Target::Part("config") => "CONFIG.md".to_owned(),
            Target::Part("merge-gate-rules") => "merge-gate/gate.toml".to_owned(),
            Target::Part("merge-gate-prompt") => "merge-gate/prompt.md".to_owned(),
            Target::Part("merge-gate-schema") => "merge-gate/verdict.schema.json".to_owned(),
            Target::Part(part) => format!("{part}.md"),
            Target::Genesis => "GENESIS.md".to_owned(),
            Target::Role(name) => format!("roles/{name}.md"),
        }
    }

    /// The language of the fenced block that holds the whole text in its part, for the merge gate's
    /// rules and schema, which a file holds as TOML and JSON (RFC 0013, "The data model").
    pub fn fence(&self) -> Option<&'static str> {
        match self {
            Target::Part("merge-gate-rules") => Some("toml"),
            Target::Part("merge-gate-schema") => Some("json"),
            _ => None,
        }
    }

    /// The collection that holds the text.
    pub(crate) fn collection(&self) -> &'static str {
        match self {
            Target::Part(_) => TEXT,
            Target::Genesis => GENESIS,
            Target::Role(_) => ROLE,
        }
    }
}

impl fmt::Display for Target {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Target::Part(part) => f.write_str(part),
            Target::Genesis => f.write_str("genesis"),
            Target::Role(name) => write!(f, "role:{name}"),
        }
    }
}

/// Whether `name` is a role's name, `^[a-z][a-z0-9-]{0,62}$` (RFC 0006), and no role of the
/// frame (RFC 0013, "The factory texts").
pub(crate) fn valid_role(name: &str) -> bool {
    let mut chars = name.chars();
    !is_frame_role(name)
        && matches!(chars.next(), Some('a'..='z'))
        && name.len() <= 63
        && chars.all(|c| matches!(c, 'a'..='z' | '0'..='9' | '-'))
}

/// A text as it stands: its object and its Markdown.
#[derive(Debug, Clone)]
pub(crate) struct Text {
    pub(crate) object: Object,
    pub(crate) markdown: String,
}

impl Text {
    /// The version of the text as it stands, computed from its Markdown.
    pub(crate) fn version(&self) -> String {
        version::of_text(&self.markdown)
    }
}

/// The text of `target` in the held factory space `space`; `None` when it has none, or a role is
/// retired.
pub(crate) async fn find(
    opened: &Opened,
    space: &Space,
    target: &Target,
) -> Result<Option<Text>, nocentraldb::Error> {
    Ok(find_retired_too(opened, space, target)
        .await?
        .filter(|text| !(matches!(target, Target::Role(_)) && retired(&text.object))))
}

/// [`find`], a retired role's text included: the reads show it.
pub(crate) async fn find_retired_too(
    opened: &Opened,
    space: &Space,
    target: &Target,
) -> Result<Option<Text>, nocentraldb::Error> {
    let objects = match target {
        Target::Part(part) => {
            opened
                .find_in(space, TEXT, "byPart", vec![Value::from(*part)])
                .await?
        }
        Target::Genesis => {
            opened
                .find_in(space, GENESIS, "byCreatedAt", Vec::new())
                .await?
        }
        Target::Role(name) => {
            opened
                .find_in(space, ROLE, "byName", vec![Value::from(name.as_str())])
                .await?
        }
    };
    let Some(object) = first(objects) else {
        return Ok(None);
    };
    let markdown = markdown(target, &object)?;
    Ok(Some(Text { object, markdown }))
}

/// Every role of the factory space `space` by name, with whether it is retired.
pub(crate) async fn every_role(
    opened: &Opened,
    space: &Space,
) -> Result<Vec<(String, bool)>, nocentraldb::Error> {
    let mut by_name: std::collections::BTreeMap<String, Vec<Object>> = Default::default();
    for object in opened
        .find_in(space, ROLE, "byCreatedAt", Vec::new())
        .await?
    {
        by_name
            .entry(field(&object, "name"))
            .or_default()
            .push(object);
    }
    Ok(by_name
        .into_iter()
        .filter(|(name, _)| valid_role(name))
        .filter_map(|(name, objects)| first(objects).map(|o| (name, retired(&o))))
        .collect())
}

/// The object created first among `objects`, ties broken by the smaller object id, deleted ones
/// left out.
fn first(objects: Vec<Object>) -> Option<Object> {
    objects
        .into_iter()
        .filter(|o| !o.deleted())
        .min_by_key(|o| (field(o, "createdAt"), o.id().to_string()))
}

/// Whether `object`, the text of `target`, is a retired role.
pub(crate) fn is_retired(target: &Target, object: &Object) -> bool {
    matches!(target, Target::Role(_)) && retired(object)
}

fn retired(object: &Object) -> bool {
    object
        .get::<bool>("retired")
        .ok()
        .flatten()
        .unwrap_or(false)
}

/// The Markdown of `object`, the text of `target`.
fn markdown(target: &Target, object: &Object) -> Result<String, nocentraldb::Error> {
    let body: Option<RichText> = object.get("body")?;
    let body = body.map(|b| file_form(b.markdown())).unwrap_or_default();
    Ok(match target {
        Target::Part(_) => body,
        Target::Genesis => out_of_space(&body),
        Target::Role(_) => version::with_prime(&field(object, "prime"), &body),
    })
}

/// `markdown`, the whole text of `target` as a file holds it, as the factory space gives it back
/// once written: its body as NoCentralDB renders the document it reads as, so a table's padding
/// and the like are gone, read back as [`markdown`] reads an object. A change records the version
/// of this form, so the history leads back through it. `markdown` itself, in its file form, when
/// the core writes no document from it.
pub(crate) fn rendered(target: &Target, markdown: &str) -> String {
    let render = |body: &str| {
        crate::genesis_text::render::render(body)
            .map(|b| file_form(&b))
            .unwrap_or_else(|| file_form(body))
    };
    match target {
        Target::Part(_) => render(markdown),
        Target::Genesis => out_of_space(&render(markdown)),
        Target::Role(_) => {
            let (prime, body) = version::split_prime(markdown);
            version::with_prime(&prime, &render(&body))
        }
    }
}

/// `markdown` as a file holds it: LF line endings, and one newline at the end unless it is empty.
/// NoCentralDB renders a body without the newline after its last block.
pub(crate) fn file_form(markdown: &str) -> String {
    let markdown = markdown.replace("\r\n", "\n");
    let trimmed = markdown.trim_end_matches('\n');
    if trimmed.is_empty() {
        String::new()
    } else {
        format!("{trimmed}\n")
    }
}

/// The string field `name` of `object`, empty when it holds none.
pub(crate) fn field(object: &Object, name: &str) -> String {
    object
        .get::<&str>(name)
        .ok()
        .flatten()
        .unwrap_or_default()
        .to_owned()
}

/// The line, counted from 1, of the first HTML in `markdown`: a comment, a tag or an HTML block,
/// outside code, as CommonMark reads it. `None` when it holds none. NoCentralDB keeps HTML out of
/// rich text (NOC-588), so a factory text holds none; an autolink and angle brackets in code are
/// no HTML.
pub fn html_line(markdown: &str) -> Option<usize> {
    first_html(markdown, false)
}

/// `text` as its part holds it: inside a fenced block of `fence`, when it has one.
pub fn fenced(text: &str, fence: Option<&str>) -> String {
    match fence {
        Some(lang) => format!("```{lang}\n{}```\n", text.replace("\r\n", "\n")),
        None => text.to_owned(),
    }
}

/// The text inside the fenced block of `fence` that `markdown` is as a whole; `markdown` itself
/// when it is no such block.
pub fn unfenced(markdown: &str, fence: Option<&str>) -> String {
    let Some(lang) = fence else {
        return markdown.to_owned();
    };
    markdown
        .strip_prefix(&format!("```{lang}\n"))
        .and_then(|rest| rest.strip_suffix("```\n"))
        .filter(|inner| !inner.contains("\n```"))
        .map(str::to_owned)
        .unwrap_or_else(|| markdown.to_owned())
}

/// [`html_line`] for a text of `target`: GENESIS may hold the owner-rules mark, which the body
/// holds as a node of its own.
pub(crate) fn html_line_of(target: &Target, markdown: &str) -> Option<usize> {
    first_html(markdown, matches!(target, Target::Genesis))
}

/// Whether `markdown` holds a table. An edit whose quote holds one, an edit inside a table, is
/// written whole, so that two devices that change one cell at once each leave one whole text, and
/// the one that lost shows in the history ([`crate::factory::change`]).
pub(crate) fn holds_table(markdown: &str) -> bool {
    use pulldown_cmark::{Event, Options, Parser, Tag};
    Parser::new_ext(markdown, Options::ENABLE_TABLES)
        .any(|event| matches!(event, Event::Start(Tag::Table(_))))
}

fn first_html(markdown: &str, mark: bool) -> Option<usize> {
    use pulldown_cmark::{Event, Options, Parser};
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    Parser::new_ext(markdown, options)
        .into_offset_iter()
        .find_map(|(event, range)| match event {
            Event::Html(text) | Event::InlineHtml(text) if !(mark && is_mark(&text)) => {
                Some(markdown[..range.start].matches('\n').count() + 1)
            }
            _ => None,
        })
}

#[cfg(test)]
mod html_tests {
    use super::*;

    #[test]
    fn a_table_is_told_from_text_that_only_looks_like_one() {
        assert!(holds_table(
            "# Config\n\n| Setting | Value |\n| --- | --- |\n| Lanes | 2 |\n"
        ));
        assert!(!holds_table("# Config\n\nLanes | 2, and no rule line.\n"));
        assert!(!holds_table(
            "# Config\n\n```\n| a | b |\n| --- | --- |\n```\n"
        ));
    }

    #[test]
    fn genesis_alone_may_hold_the_owner_rules_mark() {
        let marked = "# Product\n\n<!-- nexus-flow: owner-rules -->\n\n- Pricing.\n";
        assert_eq!(html_line_of(&Target::Genesis, marked), None);
        assert_eq!(html_line_of(&Target::Part("config"), marked), Some(3));
        assert_eq!(html_line(marked), Some(3));
        let other = "# Product\n\n<!-- nexus-flow: owner-rules -->\n\n<!-- a note -->\n";
        assert_eq!(html_line_of(&Target::Genesis, other), Some(5));
    }

    #[test]
    fn front_matter_code_and_autolinks_are_no_html() {
        let role = "---\nprime:\n  genesis: full\n---\n\n# Role\n\n`<part>` and <https://example.invalid>.\n";
        assert_eq!(html_line(role), None);
        assert_eq!(html_line("# A\n\n    <b>indented code</b>\n"), None);
    }
}

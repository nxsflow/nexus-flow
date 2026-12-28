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
use crate::genesis_text::mark::out_of_space;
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

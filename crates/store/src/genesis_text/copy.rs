//! The step from git into the space (RFC 0004, "From git into the space", "When it is written",
//! "One writer from git"). The base branch's newest change to `factory/GENESIS.md` is written into
//! the body: the whole file as the first document when the space holds none, and otherwise the
//! three-way merge of the change from the file at the body's `commit` to the newest file, onto the
//! body as it stands, as anchored edits of only the blocks it touches. Nothing is committed and
//! nothing outside the space is written.

use nocentraldb::{Object, RichText, RichTextEdit, Space, Value};

use super::blocks::{blocks, edits, merge, Edit};
use super::file;
use super::mark::into_space;
use super::read::{first, genesis, repository};
use super::render::render;
use super::source::{utc, Change, Source};
use super::writer::is_writer;
use super::{Copied, GenesisFile, GenesisSpace, GenesisTextError, COLLECTION};
use crate::clock;
use crate::opened::Checkout;
use crate::opened::Opened;

/// Writes the base branch's GENESIS into the repository space of `opened`, as far as this member
/// writes it, then the edits made in the space into the working tree's file, and reports what
/// each step did with GENESIS as the space then holds it.
pub async fn copy(opened: &Opened) -> Result<Copied, GenesisTextError> {
    let checkout = opened
        .checkout()
        .ok_or(GenesisTextError::NoCheckout)?
        .clone();
    let (space, object) = to_space(opened, &checkout).await?;
    let genesis = object.as_ref().map(genesis).transpose()?;
    let file = match (&genesis, space) {
        (None, _) | (_, GenesisSpace::Behind) => GenesisFile::Skipped,
        (Some(held), _) => match Source::open(&checkout.path, &checkout.base) {
            Some(source) => file::write(&checkout.path, &source, &held.commit, &held.markdown),
            None => GenesisFile::Skipped,
        },
    };
    Ok(Copied {
        space,
        file,
        genesis,
    })
}

/// The step from git into the space: what it did, and the space's GENESIS object afterwards.
async fn to_space(
    opened: &Opened,
    checkout: &Checkout,
) -> Result<(GenesisSpace, Option<Object>), GenesisTextError> {
    let Some((space_id, space)) = repository(opened)? else {
        let space = opened.spaces().first().map(|(id, _)| *id);
        return Err(GenesisTextError::NotHeld {
            space: space.expect("a repository is open"),
        });
    };
    let existing = first(opened, &space_id).await?;
    let report = |state, object: Option<&Object>| -> Result<_, GenesisTextError> {
        Ok((state, object.cloned()))
    };
    if !is_writer(opened, space).await? {
        return report(GenesisSpace::NotWriter, existing.as_ref());
    }
    let source = Source::open(&checkout.path, &checkout.base).ok_or(GenesisTextError::Git)?;
    let Some(change) = source.last_change() else {
        return report(GenesisSpace::Missing, existing.as_ref());
    };
    let Some(bytes) = source.file_at(&change.commit) else {
        return report(GenesisSpace::Missing, existing.as_ref());
    };
    let text = String::from_utf8(bytes).map_err(|_| GenesisTextError::NotUtf8 {
        commit: change.commit.clone(),
    })?;
    let Some(rendered) = render(&text) else {
        return report(GenesisSpace::Unsupported, existing.as_ref());
    };
    let me = me(space).await?;
    let fields = |change: &Change| {
        vec![
            ("commit", Value::from(change.commit.as_str())),
            ("committedAt", Value::from(change.committed_at.as_str())),
            ("subject", Value::from(change.subject.as_str())),
            ("base", Value::from(checkout.base.as_str())),
            ("copiedAt", Value::from(now().as_str())),
            ("author", Value::from(me.as_str())),
        ]
    };
    let Some(object) = existing else {
        opened
            .write(&space_id, |w| {
                let mut values = fields(&change);
                values.push(("body", RichText::from_markdown(into_space(&text))));
                values.push(("createdAt", Value::from(now().as_str())));
                w.create(COLLECTION, values).map(drop)
            })
            .await?;
        let object = first(opened, &space_id).await?;
        return report(GenesisSpace::Written, object.as_ref());
    };
    let held = genesis(&object)?;
    if held.commit == change.commit {
        return report(GenesisSpace::Current, Some(&object));
    }
    if behind(&source, &held.commit, &held.committed_at, &change) {
        return report(GenesisSpace::Behind, Some(&object));
    }
    let reading = space
        .read_rich_text(COLLECTION, object.id(), "body")
        .await?;
    let body = blocks(reading.markdown());
    // The file the body last took changes from; without it, such as in a shallow clone, the
    // body itself stands in, and the base branch's form wins wherever the two differ.
    let old = source
        .file_at(&held.commit)
        .and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|old| render(&old))
        .map(|old| blocks(&old))
        .unwrap_or_else(|| body.clone());
    let planned = edits(&body, &merge(&old, &body, &blocks(&rendered)));
    let state = if planned.is_empty() {
        GenesisSpace::Current
    } else {
        GenesisSpace::Written
    };
    let id = object.id();
    opened
        .write(&space_id, |w| {
            let mut values = fields(&change);
            if !planned.is_empty() {
                values.push(("body", Value::from(anchored(&reading, &planned))));
            }
            w.update(COLLECTION, id, values)
        })
        .await?;
    let object = first(opened, &space_id).await?;
    report(state, object.as_ref())
}

/// Whether this member's base branch is older than the body's `commit`: the change found is an
/// ancestor of it, or the local git does not hold it at all. Where the two have diverged, such as
/// after a force-push, the later committer date counts.
fn behind(source: &Source, body: &str, body_at: &str, change: &Change) -> bool {
    match source.is_ancestor(body, &change.commit) {
        Some(true) => false,
        Some(false) => match source.is_ancestor(&change.commit, body) {
            Some(true) => true,
            _ => body_at > change.committed_at.as_str(),
        },
        None => true,
    }
}

/// The planned edits as one anchored edit at the version read.
fn anchored(reading: &nocentraldb::RichTextReading, planned: &[Edit]) -> RichTextEdit {
    planned.iter().fold(
        RichTextEdit::at(reading.version()),
        |edit, step| match step {
            Edit::Replace { quote, replacement } => {
                edit.replace(quote.as_str(), replacement.as_str())
            }
            Edit::Append { markdown } => edit.append(markdown.as_str()),
        },
    )
}

/// This database's member in `space`, as 64 lowercase hex digits.
async fn me(space: &Space) -> Result<String, GenesisTextError> {
    space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self)
        .map(|m| m.id.to_string())
        .ok_or_else(|| GenesisTextError::Database {
            message: "this database's member is not a member of the repository space".to_owned(),
        })
}

/// Now, in UTC, `YYYY-MM-DDTHH:MM:SSZ`.
fn now() -> String {
    let seconds = i64::try_from(clock::since_epoch().as_secs()).unwrap_or(i64::MAX);
    utc(seconds).expect("now is a valid time")
}

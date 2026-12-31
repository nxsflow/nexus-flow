//! A space's factory record, written as the device that creates the factory space writes it
//! (RFC 0013, "The factory space", **Finding it.**), with the SDK's own write: the tests of the
//! reading and of the write path's refusal need one, with a `createdAt` of their choosing. And a
//! rule written into a factory space with its change record, through the store's write path, for
//! the tests of what a factory space holds.

use nocentraldb::{ObjectId, RichText, Value};

use crate::factory::guard::{CHANGE, TEXT};
use crate::factory::record::COLLECTION;
use crate::factory::text::{self, Target};
use crate::factory::{diff, version};
use crate::genesis_text::blocks::rewrite;
use crate::genesis_text::mark::into_space;
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::write::WriteError;

/// Writes a `spaceFactory` object naming `factory` into the open space `space`, created at
/// `created_at`, and returns its id.
pub async fn write_record(
    opened: &Opened,
    space: &SpaceId,
    factory: &str,
    created_at: &str,
) -> ObjectId {
    let held = opened
        .spaces()
        .iter()
        .find(|(id, _)| id == space)
        .and_then(|(_, held)| held.as_ref())
        .expect("the space is open and held");
    let mut id = None;
    held.write(|tx| {
        id = Some(tx.create(
            COLLECTION,
            [
                ("space", Value::from(factory)),
                ("author", Value::from("a member")),
                ("createdAt", Value::from(created_at)),
            ],
        )?);
        Ok(())
    })
    .await
    .expect("the record is written");
    id.expect("the create returned its id")
}

/// Writes the text of the part `config` into the open factory space `space`, with its
/// `factoryChange`, through `Opened::write`.
pub async fn write_config(opened: &Opened, space: &SpaceId) {
    opened
        .write(space, |w| {
            w.create(
                "factoryText",
                [
                    ("part", Value::from("config")),
                    ("body", RichText::from_markdown("# Config\n")),
                    ("version", Value::from("0123456789abcdef")),
                    ("createdAt", Value::from("2026-12-25T10:00:00Z")),
                ],
            )?;
            w.create(
                "factoryChange",
                [
                    ("target", Value::from("config")),
                    ("version", Value::from("0123456789abcdef")),
                    ("diff", Value::from("")),
                    ("why", Value::from("A rule of the test.")),
                    ("source", Value::from("person")),
                    ("by", Value::from("a member")),
                    ("at", Value::from("2026-12-25T10:00:00Z")),
                ],
            )
            .map(drop)
        })
        .await
        .expect("the rule is written with its change record");
}

/// Writes `markdown` as the text of the part or GENESIS `target` into the open factory space
/// `space`, creating it or replacing its body, with the `factoryChange` from the text before,
/// recorded at `at`, through `Opened::write`.
pub async fn write_text(opened: &Opened, space: &SpaceId, target: &str, markdown: &str, at: &str) {
    let parsed = Target::parse(target).expect("a part or genesis");
    let (collection, key) = match &parsed {
        Target::Part(part) => (TEXT, Some(("part", Value::from(*part)))),
        Target::Genesis => (text::GENESIS, None),
        Target::Role(_) => panic!("a role is written with write_role"),
    };
    let before = held_text(opened, space, &parsed).await;
    let body = match parsed {
        Target::Genesis => into_space(markdown),
        _ => markdown.to_owned(),
    };
    let edit = body_value(opened, space, collection, before.as_ref(), &body).await;
    let written = record(
        opened,
        space,
        target,
        collection,
        before.clone(),
        false,
        markdown,
        at,
        |values| {
            values.extend(edit);
            values.extend(key.clone());
        },
    )
    .await;
    match written {
        // The core edits no body that holds a table from Markdown: the text is replaced whole, as
        // the store's own write does.
        Err(WriteError::Database(e))
            if matches!(
                e.code(),
                nocentraldb::ErrorCode::AnchorInsideMarkup
                    | nocentraldb::ErrorCode::EditNotSupported
            ) =>
        {
            record(
                opened,
                space,
                target,
                collection,
                before,
                true,
                markdown,
                at,
                |values| {
                    values.push(("body", RichText::from_markdown(body.as_str())));
                    values.extend(key);
                },
            )
            .await
            .expect("the text is written with its change record");
        }
        written => written.expect("the text is written with its change record"),
    }
}

/// Writes the role `name` with the `prime` block `prime` and the body `body` into the open factory
/// space `space`, creating it or replacing it, with its `factoryChange` recorded at `at`.
pub async fn write_role(
    opened: &Opened,
    space: &SpaceId,
    name: &str,
    prime: &str,
    body: &str,
    at: &str,
) {
    let target = format!("role:{name}");
    let parsed = Target::parse(&target).expect("a role's name");
    let before = held_text(opened, space, &parsed).await;
    let markdown = version::with_prime(prime, body);
    let body_value = body_value(opened, space, text::ROLE, before.as_ref(), body).await;
    record(
        opened,
        space,
        &target,
        text::ROLE,
        before,
        false,
        &markdown,
        at,
        |values| {
            values.extend(body_value);
            values.push(("prime", Value::from(prime)));
            values.push(("name", Value::from(name)));
        },
    )
    .await
    .expect("the role is written with its change record");
}

/// Retires the role `name` of the open factory space `space`, with its `factoryChange` at `at`.
pub async fn retire_role(opened: &Opened, space: &SpaceId, name: &str, at: &str) {
    let target = format!("role:{name}");
    let parsed = Target::parse(&target).expect("a role's name");
    let before = held_text(opened, space, &parsed)
        .await
        .expect("the role exists");
    let version = before.version();
    let id = before.object.id();
    opened
        .write(space, |w| {
            w.update(text::ROLE, id, [("retired", Value::from(true))])?;
            w.create(CHANGE, change(&target, Some(&version), &version, "", at))
                .map(drop)
        })
        .await
        .expect("the role is retired with its change record");
}

/// Replaces the body of the part `target` in the factory space `space` with `markdown` and records
/// no change, with the SDK's own write past the store's guard: the edit no change records, which
/// a history reports.
pub async fn write_unrecorded(opened: &Opened, space: &SpaceId, target: &str, markdown: &str) {
    let parsed = Target::parse(target).expect("a part");
    let before = held_text(opened, space, &parsed)
        .await
        .expect("the part has a text");
    let id = before.object.id();
    let body = body_value(opened, space, TEXT, Some(&before), markdown).await;
    held(opened, space)
        .write(|tx| {
            tx.update(TEXT, id, body)?;
            Ok(())
        })
        .await
        .expect("the body is replaced");
}

/// The `body` value that writes `markdown`: a first document for a new text, or the anchored edit
/// of the body `before` holds; none when the body already reads so.
async fn body_value<'v>(
    opened: &Opened,
    space: &SpaceId,
    collection: &str,
    before: Option<&text::Text>,
    markdown: &str,
) -> Option<(&'v str, Value)> {
    let Some(before) = before else {
        return Some(("body", RichText::from_markdown(markdown)));
    };
    let reading = held(opened, space)
        .read_rich_text(collection, before.object.id(), "body")
        .await
        .expect("the body reads");
    rewrite(&reading, markdown).map(|edit| ("body", Value::from(edit)))
}

async fn held_text(opened: &Opened, space: &SpaceId, target: &Target) -> Option<text::Text> {
    text::find(opened, held(opened, space), target)
        .await
        .expect("the factory space reads")
}

fn held<'o>(opened: &'o Opened, space: &SpaceId) -> &'o nocentraldb::Space {
    opened
        .spaces()
        .iter()
        .find(|(id, _)| id == space)
        .and_then(|(_, held)| held.as_ref())
        .expect("the space is open and held")
}

#[allow(clippy::too_many_arguments)]
async fn record<'v>(
    opened: &Opened,
    space: &SpaceId,
    target: &str,
    collection: &str,
    before: Option<text::Text>,
    replace: bool,
    markdown: &str,
    at: &str,
    fields: impl FnOnce(&mut Vec<(&'v str, Value)>),
) -> Result<(), WriteError> {
    let version = version::of_text(markdown);
    let previous = before.as_ref().map(text::Text::version);
    let old = before.as_ref().map(|t| t.markdown.as_str()).unwrap_or("");
    let diff = diff::unified(old, markdown);
    let mut values = vec![("version", Value::from(version.as_str()))];
    fields(&mut values);
    opened
        .write(space, |w| {
            match &before {
                Some(text) if replace => {
                    w.delete(collection, text.object.id())?;
                    values.push(("createdAt", Value::from(at)));
                    w.create(collection, values).map(drop)?;
                }
                Some(text) => w.update(collection, text.object.id(), values)?,
                None => {
                    values.push(("createdAt", Value::from(at)));
                    w.create(collection, values).map(drop)?;
                }
            }
            w.create(
                CHANGE,
                change(target, previous.as_deref(), &version, &diff, at),
            )
            .map(drop)
        })
        .await
        .map(drop)
}

fn change<'v>(
    target: &str,
    previous: Option<&str>,
    version: &str,
    diff: &str,
    at: &str,
) -> Vec<(&'v str, Value)> {
    let mut values = vec![
        ("target", Value::from(target)),
        ("version", Value::from(version)),
        ("diff", Value::from(diff)),
        ("why", Value::from("A rule of the test.")),
        ("source", Value::from("person")),
        ("by", Value::from("a member")),
        ("at", Value::from(at)),
    ];
    if let Some(previous) = previous {
        values.push(("previous", Value::from(previous)));
    }
    values
}

/// Writes a `factoryProposal` with the key `key` for `target`, in the status `status`, into the
/// open repository space of `opened`, created at `created_at`.
pub async fn write_proposal(
    opened: &Opened,
    key: &str,
    target: &str,
    status: &str,
    created_at: &str,
) {
    let space = opened.spaces().first().expect("a space is open").0;
    opened
        .write(&space, |w| {
            w.create(
                "factoryProposal",
                [
                    ("key", Value::from(key)),
                    ("target", Value::from(target)),
                    ("baseVersion", Value::from("0123456789abcdef")),
                    ("body", Value::from("# A proposal\n")),
                    ("why", Value::from("A proposal of the test.")),
                    ("status", Value::from(status)),
                    ("createdAt", Value::from(created_at)),
                    ("createdBy", Value::from("a member")),
                ],
            )
            .map(drop)
        })
        .await
        .expect("the proposal is written");
}

/// Writes `markdown` as the text of the part or GENESIS `target` into the factory space of the
/// repository at `repo`, with its change record at `at`, as [`write_text`] does: for the tests
/// above the seam, which open no space themselves.
pub async fn write_rule(
    repo: &std::path::Path,
    data: &crate::data_dir::DataDir,
    keys: crate::open::DeviceKeys,
    target: &str,
    markdown: &str,
    at: &str,
) {
    let opened = crate::opened::repository(repo, data, keys.clone())
        .await
        .expect("the repository opens");
    let factory = crate::factory::record::read(&opened)
        .await
        .expect("the record reads")
        .expect("the repository space names its factory space");
    drop(opened);
    let opened = crate::opened::space(factory, None, data, keys)
        .await
        .expect("the factory space opens");
    write_text(&opened, &factory, target, markdown, at).await;
}

/// Replaces the text of the part `target` in the factory space of the repository at `repo` with
/// `markdown` and records no change, as [`write_unrecorded`] does: for the tests above the seam.
pub async fn write_rule_unrecorded(
    repo: &std::path::Path,
    data: &crate::data_dir::DataDir,
    keys: crate::open::DeviceKeys,
    target: &str,
    markdown: &str,
) {
    let opened = crate::opened::repository(repo, data, keys.clone())
        .await
        .expect("the repository opens");
    let factory = crate::factory::record::read(&opened)
        .await
        .expect("the record reads")
        .expect("the repository space names its factory space");
    drop(opened);
    let opened = crate::opened::space(factory, None, data, keys)
        .await
        .expect("the factory space opens");
    write_unrecorded(&opened, &factory, target, markdown).await;
}

/// Writes a `factoryChange` into the open factory space `factory` (`space`) that names the
/// proposal `key` of the repository space of `opened`, and leaves the proposal open: an accept
/// whose last step did not land.
pub async fn write_accepted_change(opened: &Opened, factory: &Opened, space: &SpaceId, key: &str) {
    let repository = opened.spaces().first().expect("a space is open").0;
    let (object, _) = crate::factory::proposal::find_object(opened, &repository, key)
        .await
        .expect("the proposal exists");
    let proposal = nocentraldb::Reference::new(repository.0, object.id());
    factory
        .write(space, |w| {
            let mut values = change(
                "config",
                None,
                "0123456789abcdef",
                "",
                "2026-12-28T12:00:00Z",
            );
            values.push(("proposal", Value::from(proposal)));
            w.create(CHANGE, values).map(drop)
        })
        .await
        .expect("the change is written");
}

/// Gives the repository at `dir` its space and its factory space as `nxs init` does, without the
/// shipped defaults the seam's `init` then installs: for the tests that read a factory space they
/// fill themselves.
pub async fn init_without_defaults(
    dir: &std::path::Path,
    data: &crate::data_dir::DataDir,
    keys: crate::open::DeviceKeys,
) {
    crate::space::init(dir, data, keys)
        .await
        .expect("the space and its factory space are created");
}

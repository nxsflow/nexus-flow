//! An edit made in the space, as manufakt.io's editor makes one (RFC 0004, "From the space into
//! the local file"): nexus-flow has no write that takes a text, so the tests of the step from git
//! and of the step into the file make the edit here, as an anchored edit of the body.

use nocentraldb::{RichTextEdit, Value};

use crate::genesis_text;
use crate::opened::Opened;

/// Replaces the Markdown `quote` of the body of GENESIS in the repository space of `opened` with
/// `replacement`, as one change.
pub async fn edit_in_space(opened: &Opened, quote: &str, replacement: &str) {
    let genesis = genesis_text::read(opened)
        .await
        .expect("GENESIS reads")
        .expect("the space holds GENESIS");
    let id = genesis.id.parse().expect("an object id");
    let (space_id, space) = match opened.spaces().first() {
        Some((id, Some(space))) => (*id, space),
        _ => panic!("the repository space is held"),
    };
    let reading = space
        .read_rich_text("genesisText", id, "body")
        .await
        .expect("the body reads");
    let edit = RichTextEdit::at(reading.version()).replace(quote, replacement);
    opened
        .write(&space_id, |w| {
            w.update("genesisText", id, [("body", Value::from(edit))])
        })
        .await
        .expect("the edit is written");
}

/// Gives this database's member in the repository space of `opened` the role `role` in its role
/// record, as `nxs member add` writes one: what decides who writes changes from git (RFC 0004,
/// "One writer from git").
pub async fn set_role(opened: &Opened, role: &str) {
    let me = crate::members::list(opened)
        .await
        .expect("the members read")
        .into_iter()
        .next()
        .expect("the device is a member")
        .member;
    let space_id = opened.spaces().first().expect("a space is open").0;
    let record = opened
        .find(&space_id, "spaceMember", "byMember", vec![Value::from(me)])
        .await
        .expect("the record reads")
        .remove(0)
        .id();
    opened
        .write(&space_id, |w| {
            w.update("spaceMember", record, [("role", Value::from(role))])
        })
        .await
        .expect("the role is written");
}

/// [`edit_in_space`], on the repository at or above `repository`, opened with the device's
/// database in `data` and its `keys`: for the tests of the crates that cannot name an [`Opened`].
pub async fn edit_in_space_at(
    repository: &std::path::Path,
    data: &crate::data_dir::DataDir,
    keys: crate::open::DeviceKeys,
    quote: &str,
    replacement: &str,
) {
    let opened = crate::opened::repository(repository, data, keys)
        .await
        .expect("the repository opens");
    edit_in_space(&opened, quote, replacement).await;
}

/// The body of GENESIS in the repository space of `opened`, as NoCentralDB renders it, the tags of
/// the nodes the vocabulary declares included: what the space holds, before nexus-flow reads the
/// mark back (RFC 0004, "The mark in the space").
pub async fn body_in_space(opened: &Opened) -> String {
    let genesis = genesis_text::read(opened)
        .await
        .expect("GENESIS reads")
        .expect("the space holds GENESIS");
    let id = genesis.id.parse().expect("an object id");
    let space = match opened.spaces().first() {
        Some((_, Some(space))) => space,
        _ => panic!("the repository space is held"),
    };
    space
        .read_rich_text("genesisText", id, "body")
        .await
        .expect("the body reads")
        .markdown()
        .to_owned()
}

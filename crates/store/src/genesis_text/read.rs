//! Reading GENESIS from the repository space (RFC 0004, "Public surfaces this RFC brings",
//! `Engine::genesis`): the object `genesisText.byCreatedAt` finds first, from the local copy only,
//! with or without a checkout.

use nocentraldb::{Object, RichText, Space};

use super::mark::out_of_space;
use super::{Genesis, GenesisTextError, COLLECTION};
use crate::id::SpaceId;
use crate::opened::Opened;

const BY_CREATED_AT: &str = "byCreatedAt";

/// GENESIS in the local copy of the repository space; `None` when the space holds none, or the
/// database holds none of the space yet.
pub async fn read(opened: &Opened) -> Result<Option<Genesis>, GenesisTextError> {
    let Some((space, _)) = repository(opened)? else {
        return Ok(None);
    };
    Ok(match first(opened, &space).await? {
        Some(object) => Some(genesis(&object)?),
        None => None,
    })
}

/// The repository space, the first open space, when the database holds it.
pub(super) fn repository(opened: &Opened) -> Result<Option<(SpaceId, &Space)>, GenesisTextError> {
    match opened.spaces().first() {
        Some((id, Some(space))) => Ok(Some((*id, space))),
        Some((_, None)) => Ok(None),
        None => Err(GenesisTextError::Database {
            message: "no repository space is open".to_owned(),
        }),
    }
}

/// The space's GENESIS object: the one created first, ties broken by the smaller object id.
pub(super) async fn first(
    opened: &Opened,
    space: &SpaceId,
) -> Result<Option<Object>, GenesisTextError> {
    let mut found = opened
        .find(space, COLLECTION, BY_CREATED_AT, Vec::new())
        .await?
        .into_iter()
        .filter(|o| !o.deleted());
    let Some(mut best) = found.next() else {
        return Ok(None);
    };
    for object in found {
        let (a, b) = (text(&object, "createdAt")?, text(&best, "createdAt")?);
        if a < b || (a == b && object.id().to_string() < best.id().to_string()) {
            best = object;
        }
    }
    Ok(Some(best))
}

/// `object` as a [`Genesis`], its body with the mark as the file writes it.
pub(super) fn genesis(object: &Object) -> Result<Genesis, GenesisTextError> {
    let body: Option<RichText> = object.get("body")?;
    Ok(Genesis {
        id: object.id().to_string(),
        markdown: body.map(|b| out_of_space(b.markdown())).unwrap_or_default(),
        commit: text(object, "commit")?,
        committed_at: text(object, "committedAt")?,
        subject: text(object, "subject")?,
        base: text(object, "base")?,
        copied_at: text(object, "copiedAt")?,
        author: text(object, "author")?,
        created_at: text(object, "createdAt")?,
    })
}

fn text(object: &Object, field: &str) -> Result<String, GenesisTextError> {
    Ok(object.get::<&str>(field)?.unwrap_or_default().to_owned())
}

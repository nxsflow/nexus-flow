//! An `elsewhere` line target given by key (RFC 0007, "Writing a note"): a request, a goal or
//! another repository's ticket named by its key alone is resolved against every space the
//! database holds a copy of, other than the repository space the note is written in, through
//! the `byKey` index of the kind's collection. One object, not deleted, is written as that
//! space's `{space, id, label}`, labelled with its key and title; two or more, in one space or in
//! several, refuse with `ambiguous_key`, and none with `not_found`.

use nocentraldb::Value;

use super::note::{Elsewhere, ElsewhereKind};
use super::StatusError;
use crate::coordination_keys::{GOALS, REQUESTS};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::tickets::keys::{BY_KEY, TICKETS};

/// The object of the kind `kind` whose key is `key` in the spaces `opened` holds, other than
/// `own`; `field` names the line in a refusal.
pub(super) async fn resolve(
    opened: &Opened,
    own: &SpaceId,
    kind: ElsewhereKind,
    key: &str,
    field: String,
) -> Result<Elsewhere, StatusError> {
    let collection = match kind {
        ElsewhereKind::Request => REQUESTS,
        ElsewhereKind::Goal => GOALS,
        ElsewhereKind::RemoteTicket => TICKETS,
    };
    let mut hits = Vec::new();
    for (id, space) in opened.copies().await? {
        if id == *own {
            continue;
        }
        let found = opened
            .find_in(&space, collection, BY_KEY, vec![Value::from(key)])
            .await?;
        for object in found.into_iter().filter(|object| !object.deleted()) {
            let title = object.get::<&str>("title")?.unwrap_or_default().to_owned();
            hits.push(Elsewhere {
                kind,
                space: id.to_string(),
                id: object.id().to_string(),
                label: format!("{key} {title}").trim_end().to_owned(),
            });
        }
    }
    let mut hits = hits.into_iter();
    match (hits.next(), hits.len()) {
        (None, _) => Err(StatusError::KeyNotFound {
            field,
            key: key.to_owned(),
        }),
        (Some(one), 0) => Ok(one),
        (Some(first), _) => Err(StatusError::AmbiguousKey {
            field,
            key: key.to_owned(),
            targets: std::iter::once(first)
                .chain(hits)
                .map(|e| format!("{}/{}", e.space, e.id))
                .collect(),
        }),
    }
}

//! A space a wait stops waiting for (NXS-652): one `nexus-flow.toml` names beside the repository
//! space, such as the coordination space, that this member was never added to. A pm paired into
//! the repository before the coordination space existed is no member of it until a person's
//! device adds it, and no wait brings a space the relay does not hold the member in.
//!
//! The wait tells such a space from one still being joined by the relay's `welcome`, which names
//! every space of the member on each new connection: once the wait has connected again
//! ([`crate::unheld`]), a connected database that syncs, neither holds the space nor lists it as
//! one it is joining, is not a member. The repository space is never counted here: a session
//! waiting to be added there keeps waiting, as before (NXS-598).

use crate::id::SpaceId;
use crate::open::InitError;
use crate::opened::Opened;
use crate::sync::{syncing, Behind, SpaceNotAdded};

/// Takes out of `behind` the open spaces beside the repository space this member is not in, and
/// returns them; `behind` becomes `None` when nothing else is left. `welcomed` says whether the
/// wait has connected again since it began; until then nothing is taken out.
pub(crate) async fn take(
    opened: &Opened,
    behind: &mut Option<Behind>,
    welcomed: bool,
) -> Result<Vec<SpaceNotAdded>, InitError> {
    let Some(b) = behind.as_mut() else {
        return Ok(Vec::new());
    };
    if !welcomed || b.connection != "connected" || !syncing(&b.error) {
        return Ok(Vec::new());
    }
    let repository = opened.spaces().first().map(|(id, _)| *id);
    let named: Vec<SpaceId> = opened
        .db()
        .spaces()
        .list()
        .await?
        .into_iter()
        .map(|info| SpaceId(info.id))
        .collect();
    let mut taken = Vec::new();
    b.spaces.retain(|s| {
        let open_beside = Some(s.space) != repository && opened.held(&s.space).is_some();
        if s.held || !open_beside || named.contains(&s.space) {
            return true;
        }
        taken.push(SpaceNotAdded {
            space: s.space,
            kind: opened.kind(&s.space).map_or("unknown", |k| k.name()),
        });
        false
    });
    if b.spaces.is_empty() && b.unconfirmed == 0 {
        *behind = None;
    }
    Ok(taken)
}

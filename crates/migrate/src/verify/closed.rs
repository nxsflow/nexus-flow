//! Every closed item is `done` with a work link for each commit of the base branch that names its
//! v1 id, or `canceled` when none does (RFC 0008, "Verifying", "Closed items and their work").

use nexus_flow_store::migration::closed::{self, Base};
use nexus_flow_store::migration::replay::{MovedTickets, ReplayError};
use nexus_flow_store::opened::Opened;

use super::{Mismatch, KIND_CLOSED};
use crate::replay::fold::{Fold, Value};

/// The closed items' mismatches.
pub(super) async fn check(
    opened: &Opened,
    fold: &Fold,
    moved: &MovedTickets,
    base: &Base,
) -> Result<Vec<Mismatch>, ReplayError> {
    let held = closed::resolutions(opened, moved).await?;
    let mut found = Vec::new();
    for id in fold.items() {
        let Some(state) = fold.state(&id) else {
            continue;
        };
        if state.deleted || state.field("status") != Some(Value::Text("closed".to_owned())) {
            continue;
        }
        let mut commits: Vec<String> = base
            .commits
            .iter()
            .filter(|c| closed::names_v1_id(&c.title, &id))
            .map(|c| c.commit.clone())
            .collect();
        commits.sort();
        let resolution = if commits.is_empty() {
            "canceled"
        } else {
            "done"
        };
        let space = held.get(&id).cloned().unwrap_or_default();
        if space.resolution.as_deref() != Some(resolution) {
            found.push(Mismatch::new(
                KIND_CLOSED,
                &id,
                "resolution",
                Some(resolution.to_owned()),
                space.resolution.clone(),
            ));
        }
        if space.commits != commits {
            let join = |list: &[String]| (!list.is_empty()).then(|| list.join(", "));
            found.push(Mismatch::new(
                KIND_CLOSED,
                &id,
                "work",
                join(&commits),
                join(&space.commits),
            ));
        }
    }
    Ok(found)
}

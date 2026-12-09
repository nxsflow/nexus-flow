//! Every memory that is not forgotten is the decision NEX-21's mapping gives, no forgotten memory
//! is one, and every decision file of the base branch is the decision RFC 0003's mapping gives,
//! with its record (RFC 0008, "Verifying", "Memories", "The decision files").

use nexus_flow_store::migration::decision_files::{has_record, holds};
use nexus_flow_store::migration::memories::written;
use nexus_flow_store::opened::Opened;

use super::{Mismatch, VerifyError, KIND_DECISION_FILE, KIND_MEMORY};
use crate::decision_files;
use crate::replay::memories::MemoryReplay;

/// The memories' mismatches: a memory's decision is named by its title.
pub(super) async fn memories(
    opened: &Opened,
    memory: &MemoryReplay,
) -> Result<Vec<Mismatch>, VerifyError> {
    let mut found = Vec::new();
    for (key, decision, forgotten) in memory.decisions() {
        let held = written(opened, &decision).await?;
        let title = Some(decision.title.clone());
        match (forgotten, held) {
            (false, false) => {
                found.push(Mismatch::new(KIND_MEMORY, &key, "decision", title, None));
            }
            (true, true) => {
                found.push(Mismatch::new(KIND_MEMORY, &key, "decision", None, title));
            }
            _ => {}
        }
    }
    Ok(found)
}

/// The decision files' mismatches.
pub(super) async fn files(opened: &Opened) -> Result<Vec<Mismatch>, VerifyError> {
    let mut found = Vec::new();
    for file in decision_files::expected(opened).await? {
        if !has_record(opened, &file.path).await? {
            found.push(Mismatch::new(
                KIND_DECISION_FILE,
                &file.path,
                "record",
                Some(file.path.clone()),
                None,
            ));
        }
        if !holds(opened, &file.handle, &file.title).await? {
            found.push(Mismatch::new(
                KIND_DECISION_FILE,
                &file.path,
                "decision",
                Some(file.title.clone()),
                None,
            ));
        }
    }
    Ok(found)
}

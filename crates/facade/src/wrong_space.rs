//! A write into the wrong kind of space (RFC 0001, "The model"), as a caller above the seam reads
//! it. The refusal of a coordination write comes inside the store's `WriteError`, and the seam
//! re-exports nothing of the store's write path (RFC 0003, "Append-only"), so it hands the
//! refusal out on its own.

use nexus_flow_store::requests::CoordinationError;
use nexus_flow_store::space_kind::WrongSpace;
use nexus_flow_store::write::WriteError;

/// The wrong-kind refusal inside `e`, if it is one.
pub fn coordination_wrong_space(e: &CoordinationError) -> Option<&WrongSpace> {
    match e {
        CoordinationError::Write(WriteError::WrongSpace(refusal)) => Some(refusal),
        _ => None,
    }
}

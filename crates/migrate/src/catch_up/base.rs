//! The ops the catch-up folds its base from (RFC 0008, "Catching up"): every op of the space's
//! records, together with the replica's own. An op another replica moved, which this one never
//! received, is read back from its record's payload, v1's canonical bytes, with the store's
//! decoder. A withheld record keeps no payload and stays out, as does a payload that does not
//! decode or names another op; the replica's own copy of an op is used where it holds one.

use std::collections::HashSet;

use nexus_flow_store::migration::replay::StoredRecord;
use nexus_flow_store::migration::v1_op::{self, CanonicalOp};

use crate::v1_reader::V1Op;

/// `ops`, the replica's ops in v1's order, with the ops of `records` the replica does not hold,
/// all in v1's order: `lamport`, then `site`, then `op_id`, compared bytewise.
pub(super) fn with_records(ops: &[V1Op], records: &[StoredRecord]) -> Vec<V1Op> {
    let held: HashSet<&str> = ops.iter().map(|op| op.op_id.as_str()).collect();
    let mut all: Vec<V1Op> = ops.to_vec();
    all.extend(
        records
            .iter()
            .filter(|r| !held.contains(r.origin.as_str()))
            .filter_map(|r| {
                let decoded = v1_op::decode(r.payload.as_deref()?)?;
                (decoded.op_id == r.origin).then(|| op(r, decoded))
            }),
    );
    all.sort_by(|a, b| (a.lamport, a.site, &a.op_id).cmp(&(b.lamport, b.site, &b.op_id)));
    all
}

/// The op `decoded` as the replica would hold it, with the signature envelope and verdict its
/// record `record` keeps beside the payload.
fn op(record: &StoredRecord, decoded: CanonicalOp) -> V1Op {
    let present = |text: String| (!text.is_empty()).then_some(text);
    V1Op {
        op_id: decoded.op_id,
        lamport: decoded.lamport,
        site: decoded.site,
        domain: decoded.domain,
        target_kind: decoded.target_kind,
        target_id: decoded.target_id,
        field: decoded.field,
        op_type: decoded.op_type,
        value: decoded.value,
        author: present(decoded.author),
        wall_clock: present(decoded.wall_clock),
        key_id: record.key_id.clone(),
        sig: record.sig.clone(),
        provenance: record.provenance.clone().unwrap_or_default(),
    }
}

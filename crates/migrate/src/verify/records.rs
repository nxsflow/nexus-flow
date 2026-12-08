//! Every op the run replayed has exactly one migration record in it, and a record's payload is
//! the op's canonical bytes and checks against its signature wherever v1 recorded the op as `own`
//! or `verified` (RFC 0008, "Verifying", "The migration records"). A withheld op's record keeps no
//! payload, so only its outcome is checked.

use std::collections::BTreeMap;

use nexus_flow_store::migration::replay::{self, Outcome, ReplayError, StoredRecord};
use nexus_flow_store::opened::Opened;
use nxs_foundation::signing;

use super::{Mismatch, KIND_RECORD};
use crate::replay::record::v1_op;
use crate::v1_reader::V1Op;

/// The records' mismatches.
pub(super) async fn check(
    opened: &Opened,
    run: &str,
    ops: &[V1Op],
) -> Result<Vec<Mismatch>, ReplayError> {
    let mut by_origin: BTreeMap<String, Vec<StoredRecord>> = BTreeMap::new();
    for record in replay::records(opened, run).await? {
        by_origin
            .entry(record.origin.clone())
            .or_default()
            .push(record);
    }
    let mut found = Vec::new();
    for op in ops {
        let records = by_origin.get(&op.op_id).map(Vec::as_slice).unwrap_or(&[]);
        if records.len() != 1 {
            found.push(Mismatch::new(
                KIND_RECORD,
                &op.op_id,
                "records",
                Some("1".to_owned()),
                Some(records.len().to_string()),
            ));
        }
        for record in records {
            found.extend(payload(op, record));
        }
    }
    Ok(found)
}

/// The mismatches of `record`'s payload: it is not the op's, or does not check against the op's
/// signature where it must.
fn payload(op: &V1Op, record: &StoredRecord) -> Vec<Mismatch> {
    let mut found = Vec::new();
    let Some(payload) = &record.payload else {
        if record.outcome != Outcome::Withheld {
            found.push(Mismatch::new(
                KIND_RECORD,
                &op.op_id,
                "payload",
                Some("the op".to_owned()),
                None,
            ));
        }
        return found;
    };
    let bytes = v1_op(op).canonical_bytes();
    let held = decode(payload);
    if held.as_deref() != Some(bytes.as_slice()) {
        found.push(Mismatch::new(
            KIND_RECORD,
            &op.op_id,
            "payload",
            Some("the op".to_owned()),
            Some(payload.clone()),
        ));
    }
    let signed = matches!(op.provenance.as_str(), "own" | "verified");
    if let (true, Some(key_id), Some(sig)) = (signed, &record.key_id, &record.sig) {
        if !held.is_some_and(|bytes| signing::verify(key_id, sig, &bytes)) {
            found.push(Mismatch::new(
                KIND_RECORD,
                &op.op_id,
                "sig",
                Some(sig.clone()),
                Some("does not check against the payload".to_owned()),
            ));
        }
    }
    found
}

/// `text` decoded from base64url without padding; `None` when it is not.
fn decode(text: &str) -> Option<Vec<u8>> {
    let value = |c: u8| -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        } as u32)
    };
    let bytes = text.as_bytes();
    if bytes.len() % 4 == 1 {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() * 3 / 4);
    for chunk in bytes.chunks(4) {
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= value(*c)? << (18 - 6 * i);
        }
        for i in 0..chunk.len() - 1 {
            out.push((n >> (16 - 8 * i)) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn base64url_without_padding_decodes() {
        assert_eq!(decode(""), Some(vec![]));
        assert_eq!(decode("Zg"), Some(b"f".to_vec()));
        assert_eq!(decode("Zm8"), Some(b"fo".to_vec()));
        assert_eq!(decode("Zm9v"), Some(b"foo".to_vec()));
        assert_eq!(decode("-_8"), Some(vec![0xfb, 0xff]));
        assert_eq!(decode("Z"), None);
        assert_eq!(decode("Z=g"), None);
    }
}

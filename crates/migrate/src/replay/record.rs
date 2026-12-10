//! An op's migration record (RFC 0008, "The migration records"), as every replay writes it: the
//! op's v1 coordinates, its signature envelope and its canonical bytes, from which its signature
//! can be checked again. A withheld op's record keeps no canonical bytes, which would hold the
//! text it withholds (RFC 0008, "Redacted notes").

use nexus_flow_core::model::Op;
use nexus_flow_store::migration::replay::{Outcome, Record};

use crate::v1_reader::V1Op;

/// The record of `op`, the op at `position` of the run `run`, about `item` (the op's `target_id`
/// when `None`), with the outcome `outcome`.
pub(crate) fn record(
    run: &str,
    op: &V1Op,
    position: i64,
    item: Option<&str>,
    outcome: Outcome,
) -> Record {
    Record {
        run: run.to_owned(),
        origin: op.op_id.clone(),
        position,
        kind: [&op.domain, &op.target_kind, &op.op_type, &op.field]
            .map(String::as_str)
            .join("/"),
        item: item.unwrap_or(&op.target_id).to_owned(),
        author: op.author.clone(),
        wall_clock: op.wall_clock.clone(),
        lamport: op.lamport,
        site: op.site,
        key_id: op.key_id.clone(),
        sig: op.sig.clone(),
        provenance: op.provenance.clone(),
        payload: (outcome != Outcome::Withheld).then(|| base64url(&v1_op(op).canonical_bytes())),
        outcome,
    }
}

/// The op as v1's reducers take it.
pub(crate) fn v1_op(op: &V1Op) -> Op {
    Op {
        op_id: op.op_id.clone(),
        lamport: op.lamport,
        site: op.site,
        domain: op.domain.clone(),
        target_kind: op.target_kind.clone(),
        target_id: op.target_id.clone(),
        field: op.field.clone(),
        op_type: op.op_type.clone(),
        value: op.value.clone(),
        author: op.author.clone().unwrap_or_default(),
        wall_clock: op.wall_clock.clone().unwrap_or_default(),
        key_id: op.key_id.clone(),
        sig: op.sig.clone(),
    }
}

/// `bytes` in base64url without padding, as v1 writes its signatures.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let n = chunk
            .iter()
            .enumerate()
            .fold(0u32, |n, (i, b)| n | (u32::from(*b) << (16 - 8 * i)));
        for i in 0..=chunk.len() {
            out.push(ALPHABET[(n >> (18 - 6 * i) & 63) as usize] as char);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::base64url;

    #[test]
    fn base64url_has_no_padding() {
        assert_eq!(base64url(b""), "");
        assert_eq!(base64url(b"f"), "Zg");
        assert_eq!(base64url(b"fo"), "Zm8");
        assert_eq!(base64url(b"foo"), "Zm9v");
        assert_eq!(base64url(&[0xfb, 0xff]), "-_8");
    }
}

use super::{decode, CanonicalOp};

/// `bytes` in base64url without padding.
fn base64url(bytes: &[u8]) -> String {
    const ALPHABET: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::new();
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

/// v1's canonical bytes of an op, built field by field as v1's `canonical_bytes` writes them.
fn canonical(value: Option<&[u8]>, lamport: i64, site: i64) -> Vec<u8> {
    fn field(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
        out.extend_from_slice(bytes);
    }
    let mut out = b"nxs-op/2".to_vec();
    field(&mut out, b"op-9");
    field(&mut out, &lamport.to_be_bytes());
    field(&mut out, &site.to_be_bytes());
    for f in [
        &b"task"[..],
        b"edge",
        b"ab.1\x1fab.2\x1fdep",
        b"present",
        b"add",
    ] {
        field(&mut out, f);
    }
    match value {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            field(&mut out, v);
        }
    }
    field(&mut out, "Ana Lück".as_bytes());
    field(&mut out, b"2025-03-01T05:06:07Z");
    out
}

#[test]
fn a_payload_decodes_to_every_field_of_the_op() {
    let op = decode(&base64url(&canonical(Some(b"tag"), 42, 3))).unwrap();
    assert_eq!(
        op,
        CanonicalOp {
            op_id: "op-9".to_owned(),
            lamport: 42,
            site: 3,
            domain: "task".to_owned(),
            target_kind: "edge".to_owned(),
            target_id: "ab.1\u{1f}ab.2\u{1f}dep".to_owned(),
            field: "present".to_owned(),
            op_type: "add".to_owned(),
            value: Some("tag".to_owned()),
            author: "Ana Lück".to_owned(),
            wall_clock: "2025-03-01T05:06:07Z".to_owned(),
        }
    );
}

#[test]
fn an_op_without_a_value_decodes_with_none() {
    let op = decode(&base64url(&canonical(None, 1, 1))).unwrap();
    assert_eq!(op.value, None);
}

#[test]
fn a_negative_lamport_or_site_keeps_its_sign() {
    let op = decode(&base64url(&canonical(None, -5, -1))).unwrap();
    assert_eq!((op.lamport, op.site), (-5, -1));
}

#[test]
fn bytes_that_are_not_v1s_canonical_form_do_not_decode() {
    let good = canonical(Some(b"tag"), 42, 3);
    let mut short_lamport = b"nxs-op/2".to_vec();
    short_lamport.extend_from_slice(&4u64.to_be_bytes());
    short_lamport.extend_from_slice(b"op-9");
    short_lamport.extend_from_slice(&4u64.to_be_bytes());
    short_lamport.extend_from_slice(&[0, 0, 0, 7]);
    short_lamport.extend_from_slice(&good[8 + 8 + 4 + 8 + 8..]);
    let bad: [Vec<u8>; 5] = [
        Vec::new(),
        [&b"nxs-op/1"[..], &good[8..]].concat(),
        good[..good.len() - 1].to_vec(),
        [&good[..], b"x"].concat(),
        canonical(Some(&[0xff, 0xfe]), 1, 1),
    ];
    for bytes in bad.iter().chain([&short_lamport]) {
        assert_eq!(decode(&base64url(bytes)), None, "{bytes:?}");
    }
    assert_eq!(decode("not base64!"), None);
}

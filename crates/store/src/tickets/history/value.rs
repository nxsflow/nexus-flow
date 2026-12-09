//! The value a v1 op wrote, read back from its migration record's `payload`: v1's canonical op
//! bytes (`nxs-op/2`, RFC 0008, "The migration records"), base64url without padding. The bytes
//! are the tag, then each field of the op length-prefixed (8 bytes, big-endian), with a presence
//! byte before `value`. They are decoded here, in the store, so no v1 crate is needed to read them.
//!
//! The value is given as v1's `--json` gives the field it wrote (RFC 0002, "Commands, JSON and the
//! seam"; NXS-366): v1 kept every item field, note and single custom field as text and gave it as
//! a string, and gave a list field's entry as `{value, label}`. An op that writes no value has none: a removal, whose bytes hold only the tags it
//! observed, an add of a link, label or thread link, which v1 writes without a value, and an op
//! that cleared a field. An entry added to a list field gives the entry with its label, and a
//! supersede of chunks gives the new chunk. Bytes that cannot be decoded give no value either, so
//! one such record never fails the history it is part of.

use super::V1Value;

/// The tag in front of v1's canonical op bytes.
const CANONICAL_FORM: &[u8] = b"nxs-op/2";

/// The value the v1 op whose canonical bytes `payload` holds wrote, as v1's `--json` gives it;
/// `None` for an op that writes no value, for a record without a payload, and for a payload that
/// is not v1's canonical bytes.
pub(super) fn value(payload: Option<&str>) -> Option<V1Value> {
    let op = Op::decode(&from_base64url(payload?)?)?;
    let value = op.value?;
    match (op.target_kind.as_str(), op.op_type.as_str()) {
        (_, "remove") | ("edge" | "label" | "thread_link", _) => None,
        ("field", "add") => entry(&value),
        ("chunk", "supersede") => value
            .split_once(CHUNK_PAYLOAD_SEP)
            .map(|(_, chunk)| V1Value::Text(chunk.to_owned())),
        _ => Some(V1Value::Text(value)),
    }
}

/// The list-field entry an entry add's value holds: the value, then [`ENTRY_SEP`] and the label
/// when there is one; `None` for an empty value or label, or a second separator.
fn entry(raw: &str) -> Option<V1Value> {
    let (value, label) = match raw.split_once(ENTRY_SEP) {
        Some((value, label)) => (value, Some(label)),
        None => (raw, None),
    };
    let label_ok = label.is_none_or(|l| !l.is_empty() && !l.contains(ENTRY_SEP));
    (!value.is_empty() && label_ok).then(|| V1Value::Entry {
        value: value.to_owned(),
        label: label.map(str::to_owned),
    })
}

/// The separator between a list-field entry's value and its label.
const ENTRY_SEP: char = '\u{1f}';

/// The separator between the chunks a supersede replaces and its new chunk.
const CHUNK_PAYLOAD_SEP: char = '\u{1e}';

/// The fields of a v1 op its value is read with.
struct Op {
    target_kind: String,
    op_type: String,
    value: Option<String>,
}

impl Op {
    /// The op whose canonical bytes are `bytes`, or `None` when they are not v1's canonical form:
    /// another tag, a field cut short, text that is not UTF-8, or bytes left over.
    fn decode(bytes: &[u8]) -> Option<Op> {
        let mut bytes = Reader(bytes.strip_prefix(CANONICAL_FORM)?);
        // op_id, lamport, site, domain, then the target, its id, the field and the op.
        for _ in 0..4 {
            bytes.field()?;
        }
        let target_kind = bytes.text()?;
        bytes.field()?;
        bytes.field()?;
        let op_type = bytes.text()?;
        let value = match bytes.byte()? {
            0 => None,
            1 => Some(bytes.text()?),
            _ => return None,
        };
        // author and wall_clock end the bytes.
        bytes.field()?;
        bytes.field()?;
        bytes.0.is_empty().then_some(Op {
            target_kind,
            op_type,
            value,
        })
    }
}

/// The canonical bytes not read yet.
struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    /// The next byte.
    fn byte(&mut self) -> Option<u8> {
        let (byte, rest) = self.0.split_first()?;
        self.0 = rest;
        Some(*byte)
    }

    /// The next field: its 8-byte big-endian length, then that many bytes.
    fn field(&mut self) -> Option<&'a [u8]> {
        let (len, rest) = self.0.split_first_chunk::<8>()?;
        let len = usize::try_from(u64::from_be_bytes(*len)).ok()?;
        if len > rest.len() {
            return None;
        }
        let (field, rest) = rest.split_at(len);
        self.0 = rest;
        Some(field)
    }

    /// The next field as UTF-8 text.
    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.field()?.to_vec()).ok()
    }
}

/// The bytes the base64url text `text`, without padding, holds; `None` for any other text.
fn from_base64url(text: &str) -> Option<Vec<u8>> {
    let sextet = |c: u8| -> Option<u32> {
        Some(u32::from(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'-' => 62,
            b'_' => 63,
            _ => return None,
        }))
    };
    let mut bytes = Vec::with_capacity(text.len() / 4 * 3 + 2);
    for chunk in text.as_bytes().chunks(4) {
        if chunk.len() == 1 {
            return None;
        }
        let mut n = 0u32;
        for (i, c) in chunk.iter().enumerate() {
            n |= sextet(*c)? << (18 - 6 * i);
        }
        bytes.extend((0..chunk.len() - 1).map(|i| (n >> (16 - 8 * i)) as u8));
    }
    Some(bytes)
}

/// The canonical bytes of a `task` op on `target_kind` with `field`, `op_type` and `value`, in
/// base64url without padding, as a run of the move stores them in a record's `payload`.
#[cfg(any(test, feature = "test-support"))]
pub fn payload(target_kind: &str, field: &str, op_type: &str, value: Option<&str>) -> String {
    fn field_bytes(out: &mut Vec<u8>, bytes: &[u8]) {
        out.extend_from_slice(&(bytes.len() as u64).to_be_bytes());
        out.extend_from_slice(bytes);
    }
    let mut out = CANONICAL_FORM.to_vec();
    field_bytes(&mut out, b"op-1");
    field_bytes(&mut out, &7i64.to_be_bytes());
    field_bytes(&mut out, &1i64.to_be_bytes());
    field_bytes(&mut out, b"task");
    field_bytes(&mut out, target_kind.as_bytes());
    field_bytes(&mut out, b"ab.1");
    field_bytes(&mut out, field.as_bytes());
    field_bytes(&mut out, op_type.as_bytes());
    match value {
        None => out.push(0),
        Some(v) => {
            out.push(1);
            field_bytes(&mut out, v.as_bytes());
        }
    }
    field_bytes(&mut out, b"ana");
    field_bytes(&mut out, b"2025-03-01T05:06:07Z");
    base64url(&out)
}

/// `bytes` in base64url without padding.
#[cfg(any(test, feature = "test-support"))]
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

#[cfg(test)]
mod tests {
    use super::{base64url, from_base64url, payload, value};
    use crate::tickets::V1Value;

    fn of(target_kind: &str, field: &str, op_type: &str, v: Option<&str>) -> Option<V1Value> {
        value(Some(&payload(target_kind, field, op_type, v)))
    }

    fn text(text: &str) -> Option<V1Value> {
        Some(V1Value::Text(text.to_owned()))
    }

    fn entry(value: &str, label: Option<&str>) -> Option<V1Value> {
        Some(V1Value::Entry {
            value: value.to_owned(),
            label: label.map(str::to_owned),
        })
    }

    #[test]
    fn an_item_set_gives_the_text_it_wrote() {
        assert_eq!(
            of("item", "title", "set", Some("Queue writes")),
            text("Queue writes")
        );
        assert_eq!(of("item", "priority", "set", Some("1")), text("1"));
        assert_eq!(of("item", "deleted", "set", Some("1")), text("1"));
    }

    #[test]
    fn a_set_under_another_merge_strategy_gives_its_text() {
        assert_eq!(
            of("item", "description", "set_crdt_text", Some("Body")),
            text("Body")
        );
    }

    #[test]
    fn text_keeps_every_character_it_has() {
        let written = "Grüße\nzweite Zeile, \"zitiert\" 🦀";
        assert_eq!(of("item", "title", "set", Some(written)), text(written));
        assert_eq!(of("item", "title", "set", Some("")), text(""));
    }

    #[test]
    fn a_cleared_field_has_no_value() {
        assert_eq!(of("item", "due", "set", None), None);
    }

    #[test]
    fn a_note_custom_field_and_chunk_give_their_text() {
        assert_eq!(
            of("note", "body", "note_add", Some("Looked into it")),
            text("Looked into it")
        );
        assert_eq!(of("note", "deleted", "set", Some("1")), text("1"));
        assert_eq!(of("field", "estimate", "set", Some("3d")), text("3d"));
        assert_eq!(of("chunk", "log", "append", Some("line")), text("line"));
    }

    #[test]
    fn a_list_entry_gives_its_value_and_label_as_v1s_json_gives_an_entry() {
        assert_eq!(
            of("field", "reviewers", "add", Some("ana\u{1f}work")),
            entry("ana", Some("work"))
        );
        assert_eq!(
            of("field", "reviewers", "add", Some("ben")),
            entry("ben", None)
        );
    }

    #[test]
    fn a_malformed_list_entry_has_no_value() {
        for raw in ["", "\u{1f}work", "ana\u{1f}", "ana\u{1f}work\u{1f}home"] {
            assert_eq!(of("field", "reviewers", "add", Some(raw)), None, "{raw:?}");
        }
    }

    #[test]
    fn a_supersede_gives_the_new_chunk() {
        assert_eq!(
            of(
                "chunk",
                "log",
                "supersede",
                Some("op-1\u{1f}op-2\u{1e}merged")
            ),
            text("merged")
        );
    }

    #[test]
    fn adds_of_links_labels_and_thread_links_have_no_value() {
        for kind in ["edge", "label", "thread_link"] {
            assert_eq!(of(kind, "present", "add", None), None, "{kind}");
        }
    }

    #[test]
    fn a_removal_has_no_value() {
        for kind in ["edge", "label", "thread_link"] {
            assert_eq!(
                of(kind, "present", "remove", Some("op-1\u{1f}op-2")),
                None,
                "{kind}"
            );
        }
        assert_eq!(of("field", "reviewers", "remove", Some("op-1")), None);
    }

    #[test]
    fn a_record_without_a_payload_has_no_value() {
        assert_eq!(value(None), None);
    }

    #[test]
    fn a_payload_that_is_not_v1s_canonical_bytes_has_no_value() {
        let good = payload("item", "title", "set", Some("Queue writes"));
        let cut = &good[..good.len() - 6];
        let bytes = from_base64url(&good).unwrap();
        let other_tag = base64url(&[&b"nxs-op/1"[..], &bytes[8..]].concat());
        for bad in [
            "",
            "cGF5bG9hZA",
            "not base64!",
            cut,
            &other_tag,
            &format!("{good}AAAA"),
        ] {
            assert_eq!(value(Some(bad)), None, "{bad}");
        }
    }

    #[test]
    fn a_value_that_is_not_utf8_has_no_value() {
        let mut bytes = b"nxs-op/2".to_vec();
        for f in [&b"op-1"[..], &7i64.to_be_bytes(), &1i64.to_be_bytes()] {
            bytes.extend_from_slice(&(f.len() as u64).to_be_bytes());
            bytes.extend_from_slice(f);
        }
        for f in [&b"task"[..], b"item", b"ab.1", b"title", b"set"] {
            bytes.extend_from_slice(&(f.len() as u64).to_be_bytes());
            bytes.extend_from_slice(f);
        }
        bytes.push(1);
        bytes.extend_from_slice(&2u64.to_be_bytes());
        bytes.extend_from_slice(&[0xff, 0xfe]);
        for f in [&b"ana"[..], b"2025-03-01T05:06:07Z"] {
            bytes.extend_from_slice(&(f.len() as u64).to_be_bytes());
            bytes.extend_from_slice(f);
        }
        assert_eq!(value(Some(&base64url(&bytes))), None);
    }
}

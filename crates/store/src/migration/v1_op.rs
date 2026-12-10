//! A v1 op read back from its migration record's `payload`: v1's canonical op bytes (`nxs-op/2`,
//! RFC 0008, "The migration records"), base64url without padding. The bytes are the tag, then
//! each field of the op length-prefixed (8 bytes, big-endian), with a presence byte before
//! `value`; `lamport` and `site` are 8 bytes each, big-endian. They are decoded here, in the
//! store, so no v1 crate is needed to read them: `nxs ticket history` reads the value an op wrote
//! (NXS-366), and the catch-up of late ops folds the ops the space's records hold (NXS-379).

/// The tag in front of v1's canonical op bytes.
const CANONICAL_FORM: &[u8] = b"nxs-op/2";

/// The fields of a v1 op its canonical bytes hold. The signature envelope and the receiver's
/// verdict are not among them; the record keeps those beside the payload.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CanonicalOp {
    pub op_id: String,
    pub lamport: i64,
    pub site: i64,
    pub domain: String,
    pub target_kind: String,
    pub target_id: String,
    pub field: String,
    pub op_type: String,
    pub value: Option<String>,
    pub author: String,
    pub wall_clock: String,
}

/// The op whose canonical bytes the base64url text `payload` holds, or `None` when it does not
/// hold v1's canonical form: text that is not base64url, another tag, a field cut short, a number
/// that is not 8 bytes, text that is not UTF-8, or bytes left over.
pub fn decode(payload: &str) -> Option<CanonicalOp> {
    let bytes = from_base64url(payload)?;
    let mut bytes = Reader(bytes.strip_prefix(CANONICAL_FORM)?);
    let op_id = bytes.text()?;
    let lamport = bytes.number()?;
    let site = bytes.number()?;
    let domain = bytes.text()?;
    let target_kind = bytes.text()?;
    let target_id = bytes.text()?;
    let field = bytes.text()?;
    let op_type = bytes.text()?;
    let value = match bytes.byte()? {
        0 => None,
        1 => Some(bytes.text()?),
        _ => return None,
    };
    let author = bytes.text()?;
    let wall_clock = bytes.text()?;
    bytes.0.is_empty().then_some(CanonicalOp {
        op_id,
        lamport,
        site,
        domain,
        target_kind,
        target_id,
        field,
        op_type,
        value,
        author,
        wall_clock,
    })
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

    /// The next field as an 8-byte big-endian signed number.
    fn number(&mut self) -> Option<i64> {
        Some(i64::from_be_bytes(self.field()?.try_into().ok()?))
    }
}

/// The bytes the base64url text `text`, without padding, holds; `None` for any other text.
pub(crate) fn from_base64url(text: &str) -> Option<Vec<u8>> {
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

#[cfg(test)]
mod tests;

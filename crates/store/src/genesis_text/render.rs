//! GENESIS as NoCentralDB renders it (RFC 0004, "From git into the space": blocks are compared as
//! NoCentralDB's rendering writes them). A file is read into a document with the same reading a
//! first document gets, and rendered back to Markdown, without a database: `ncdb-core`'s
//! `rich_text::anchor::from_markdown` and `rich_text::read::markdown`, at the SDK's pin. Markdown
//! the core writes no document from, such as HTML (the mark of the rules on what comes back to
//! the owner among it, until NOC-902) or an image, renders as nothing.

use ncdb_core::rich_text::{anchor, read, State};

/// The client id the scratch document is written under; it is no part of the rendering.
const CLIENT: u64 = 1;

/// `markdown` as NoCentralDB renders the document it reads as; `None` when the core writes no
/// document from it.
pub(crate) fn render(markdown: &str) -> Option<String> {
    let update = anchor::from_markdown(markdown, CLIENT)?;
    let state = State::from_bytes(&state_bytes(&update)).ok()?;
    Some(read::markdown(&state))
}

/// The bytes of a rich-text state that holds `document` and nothing else, in the canonical CBOR
/// `State::bytes` writes: `{1: document, 2: [], 3: {}}`.
fn state_bytes(document: &[u8]) -> Vec<u8> {
    let mut out = vec![0xa3, 0x01];
    let len = document.len();
    match len {
        0..24 => out.push(0x40 | len as u8),
        24..0x100 => out.extend([0x58, len as u8]),
        0x100..0x1_0000 => {
            out.push(0x59);
            out.extend((len as u16).to_be_bytes());
        }
        _ => {
            out.push(0x5a);
            out.extend((len as u32).to_be_bytes());
        }
    }
    out.extend_from_slice(document);
    out.extend([0x02, 0x80, 0x03, 0xa0]);
    out
}

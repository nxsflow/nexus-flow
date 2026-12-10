//! The full-text cache of `search` (RFC 0002, "Indexes"): the searchable texts of every ticket
//! of a space, each folded to lower case once, so a search matches against them without folding
//! them again. RFC 0002's stop-gap until NoCentralDB offers full-text search (R15).
//!
//! The cache is one file, `search`, in `derived/<member id>/` (RFC 0001, "Derived state"). Its
//! first line is the version it was built at, a digest of every text it holds and of the objects
//! they come from; a search computes the version of the texts as they are now, and builds the
//! cache again whenever the version in the file differs, or the file is missing or cannot be
//! read. So the cache answers only for the texts it was built from, and deleting it changes no
//! answer. Each line after the first is one ticket: its object id, then each of its texts, with
//! a tab before each text and the tab, line break, carriage return and backslash in a text
//! escaped.

use std::fs;
use std::path::Path;

/// The name of the cache's file in `derived/<member id>/`.
pub(crate) const FILE: &str = "search";

/// The texts of one ticket, as a search reads them: its object id, and its texts in any order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Entry {
    pub id: String,
    pub texts: Vec<String>,
}

/// The cache: each ticket's texts in lower case, built at `version`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Cache {
    pub version: String,
    pub entries: Vec<Entry>,
}

impl Cache {
    /// The cache of `entries`, each text folded to lower case, at `version`.
    pub(crate) fn build(version: String, entries: &[Entry]) -> Cache {
        let entries = entries
            .iter()
            .map(|e| Entry {
                id: e.id.clone(),
                texts: e.texts.iter().map(|t| t.to_lowercase()).collect(),
            })
            .collect();
        Cache { version, entries }
    }

    /// The object ids of the tickets one of whose texts holds `text`, ignoring case, in the
    /// order of the entries.
    pub(crate) fn matching(&self, text: &str) -> Vec<&str> {
        let needle = text.to_lowercase();
        self.entries
            .iter()
            .filter(|e| e.texts.iter().any(|t| t.contains(&needle)))
            .map(|e| e.id.as_str())
            .collect()
    }

    /// The cache in the file `search` of `dir` when it was built at `version`; `None` when the
    /// file is missing, cannot be read or was built at another version.
    pub(crate) fn load(dir: &Path, version: &str) -> Option<Cache> {
        let text = fs::read_to_string(dir.join(FILE)).ok()?;
        let mut lines = text.split('\n');
        if lines.next()? != version {
            return None;
        }
        let mut entries = Vec::new();
        for line in lines.filter(|l| !l.is_empty()) {
            let mut fields = line.split('\t');
            let id = fields.next()?.to_owned();
            let texts = fields.map(unescape).collect::<Option<Vec<_>>>()?;
            entries.push(Entry { id, texts });
        }
        Some(Cache {
            version: version.to_owned(),
            entries,
        })
    }

    /// Writes the cache into the file `search` of `dir`. A cache that cannot be written is left
    /// as it is: no answer needs it.
    pub(crate) fn keep(&self, dir: &Path) {
        let mut text = format!("{}\n", self.version);
        for entry in &self.entries {
            text.push_str(&entry.id);
            for t in &entry.texts {
                text.push('\t');
                text.push_str(&escape(t));
            }
            text.push('\n');
        }
        let temporary = dir.join(format!("{FILE}.new"));
        if fs::create_dir_all(dir).is_ok() && fs::write(&temporary, text).is_ok() {
            let _ = fs::rename(&temporary, dir.join(FILE));
        }
    }
}

/// The version of `entries`: 64-bit FNV-1a over each ticket's id and texts, in the order given,
/// as 16 lowercase hex digits, the same on every machine.
pub(crate) fn version(entries: &[Entry]) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut feed = |bytes: &[u8]| {
        for byte in bytes {
            hash ^= u64::from(*byte);
            hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
        }
    };
    for entry in entries {
        feed(entry.id.as_bytes());
        for text in &entry.texts {
            feed(&[0x1f]);
            feed(&text.len().to_le_bytes());
            feed(text.as_bytes());
        }
        feed(&[0x1e]);
    }
    format!("{hash:016x}")
}

fn escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\t' => out.push_str("\\t"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            c => out.push(c),
        }
    }
    out
}

/// `text` with [`escape`] undone; `None` when it holds an escape `escape` does not write.
fn unescape(text: &str) -> Option<String> {
    let mut out = String::with_capacity(text.len());
    let mut chars = text.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next()? {
            '\\' => '\\',
            't' => '\t',
            'n' => '\n',
            'r' => '\r',
            _ => return None,
        });
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_text_survives_the_file() {
        let dir = std::env::temp_dir().join(format!("nxs-search-unit-{}", std::process::id()));
        let entries = [Entry {
            id: "a".to_owned(),
            texts: vec!["Tab\there\nline\\back\r".to_owned(), String::new()],
        }];
        let cache = Cache::build(version(&entries), &entries);
        cache.keep(&dir);
        let loaded = Cache::load(&dir, &cache.version);
        let _ = fs::remove_dir_all(&dir);
        assert_eq!(loaded, Some(cache));
    }

    #[test]
    fn the_version_moves_with_any_text() {
        let one = [Entry {
            id: "a".to_owned(),
            texts: vec!["ab".to_owned(), "c".to_owned()],
        }];
        let two = [Entry {
            id: "a".to_owned(),
            texts: vec!["a".to_owned(), "bc".to_owned()],
        }];
        assert_ne!(version(&one), version(&two));
    }
}

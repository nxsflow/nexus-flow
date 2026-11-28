//! What a commit's title names (RFC 0002, "Ticket ids", "Derived state"): keys such as `ka.42`,
//! ranges such as `ka.13..ka.23`, and PR numbers written `(#143)`, the squash default.
//!
//! A key counts only as a whole token: the character before it is no ASCII letter, digit, `_` or
//! `.`, and the one after it no ASCII letter, digit or `_`, so `ka.420` and `xka.42` name no
//! `ka.42`; its number is written as a key's is, without a leading zero. A range names every key
//! of its tag from its first number to its last, both included. A range never spans two tags: one
//! whose ends have two tags, or whose first number is above its last, names its two ends and
//! nothing between them.

use crate::members::tags::Tag;
use crate::tickets::keys::Key;

/// What one title names.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct Title {
    /// Each key named, as a range of one tag: a key alone is a range from its number to itself.
    ranges: Vec<(Tag, u64, u64)>,
    /// Each PR number written `(#n)`.
    prs: Vec<u64>,
}

impl Title {
    pub(super) fn parse(title: &str) -> Title {
        let bytes = title.as_bytes();
        let mut named = Title::default();
        let mut at = 0;
        while at < bytes.len() {
            if at == 0 || !is_word(bytes[at - 1]) && bytes[at - 1] != b'.' {
                if let Some((first, end)) = key_at(bytes, at) {
                    let range = bytes[end..]
                        .starts_with(b"..")
                        .then(|| key_at(bytes, end + 2))
                        .flatten();
                    match range {
                        Some((last, after)) => {
                            if first.tag == last.tag && first.number <= last.number {
                                named.ranges.push((first.tag, first.number, last.number));
                            } else {
                                named.single(first);
                                named.single(last);
                            }
                            at = after;
                        }
                        None => {
                            named.single(first);
                            at = end;
                        }
                    }
                    continue;
                }
            }
            if let Some((number, after)) = pr_at(bytes, at) {
                named.prs.push(number);
                at = after;
                continue;
            }
            at += 1;
        }
        named
    }

    /// Whether the title names `key`, alone or in a range.
    pub(super) fn names(&self, key: &Key) -> bool {
        self.ranges
            .iter()
            .any(|(tag, first, last)| *tag == key.tag && (*first..=*last).contains(&key.number))
    }

    /// Whether the title writes the PR number `number` as `(#number)`.
    pub(super) fn names_pr(&self, number: u64) -> bool {
        self.prs.contains(&number)
    }

    fn single(&mut self, key: Key) {
        self.ranges.push((key.tag, key.number, key.number));
    }
}

/// The key that starts at `at` and ends before a character that is no part of a word, with the
/// offset after it.
fn key_at(bytes: &[u8], at: usize) -> Option<(Key, usize)> {
    let digits = bytes.get(at + 3..)?;
    if bytes.get(at + 2) != Some(&b'.') {
        return None;
    }
    let len = digits.iter().take_while(|b| b.is_ascii_digit()).count();
    let end = at + 3 + len;
    if len == 0 || bytes.get(end).is_some_and(|b| is_word(*b)) {
        return None;
    }
    let text = std::str::from_utf8(&bytes[at..end]).ok()?;
    Some((text.parse().ok()?, end))
}

/// The PR number written `(#n)` at `at`, with the offset after it.
fn pr_at(bytes: &[u8], at: usize) -> Option<(u64, usize)> {
    let rest = bytes.get(at..)?.strip_prefix(b"(#")?;
    let len = rest.iter().take_while(|b| b.is_ascii_digit()).count();
    if len == 0 || rest.get(len) != Some(&b')') {
        return None;
    }
    let number = std::str::from_utf8(&rest[..len]).ok()?.parse().ok()?;
    Some((number, at + 2 + len + 1))
}

fn is_word(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

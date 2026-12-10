//! The pages of `list` (RFC 0002, "Commands, JSON and the seam"): a limit cuts the list, and
//! with `paginate` each page hands out the token of the next until the last.
//!
//! A token is `<digest>.<position>`, the digest naming the list the page was cut from: the
//! query's filters and order, and the object ids of every ticket in it, in order. A token answers
//! only while the list is still that list, so no page skips or repeats a ticket; otherwise, and
//! for a token this query did not hand out, the first page of the list as it is now answers,
//! with `restarted`. Every answer is computed from the tickets as they are now.
//!
//! The list a token was handed out for is kept in a cache under `derived/<member id>/pages/`
//! (RFC 0001, "Derived state"), one file per list, named by its digest; a token whose list is
//! there is checked against it, one whose list is not against its digest, so deleting the cache
//! changes no answer. The cache keeps at most [`KEPT`] lists, the newest.

use std::fs;
use std::path::{Path, PathBuf};

use super::{NextPage, Ticket};

/// How many lists the cache keeps at most.
const KEPT: usize = 64;

/// How a list is cut, as a query asks for it.
pub(super) struct Cut<'a> {
    pub limit: Option<usize>,
    pub paginate: bool,
    pub token: Option<&'a str>,
}

/// `items`, the whole list of the query described by `fingerprint`, cut as `cut` asks, with the
/// cache in `cache`, when there is one.
pub(super) fn cut(
    cache: Option<PathBuf>,
    fingerprint: &str,
    mut items: Vec<Ticket>,
    cut: Cut,
) -> NextPage {
    let total = items.len();
    let Some(size) = cut.limit.filter(|_| cut.paginate) else {
        items.truncate(cut.limit.unwrap_or(total));
        return NextPage {
            items,
            total,
            ..NextPage::default()
        };
    };
    let text = snapshot(fingerprint, &items);
    let digest = digest(&text);
    let start = cut
        .token
        .and_then(|token| resume(cache.as_deref(), token, &text, &digest, total));
    let restarted = cut.token.is_some() && start.is_none();
    let start = start.unwrap_or(0);
    let end = start.saturating_add(size).min(total);
    let next_token = (end < total).then(|| {
        if let Some(dir) = &cache {
            keep(dir, &digest, &text);
        }
        format!("{digest}.{end}")
    });
    NextPage {
        items: items.drain(start..end).collect(),
        total,
        start,
        next_token,
        restarted,
    }
}

/// Where the page that `token` asks for starts, when `token` names the list `text` with the
/// digest `digest` and a position inside it after its start; `None` otherwise.
fn resume(
    cache: Option<&Path>,
    token: &str,
    text: &str,
    digest: &str,
    total: usize,
) -> Option<usize> {
    let (named, position) = token.rsplit_once('.')?;
    let position: usize = position.parse().ok()?;
    if !is_digest(named) || position == 0 || position >= total {
        return None;
    }
    let same = match cache.and_then(|dir| fs::read_to_string(dir.join(named)).ok()) {
        Some(kept) => kept == text,
        None => named == digest,
    };
    same.then_some(position)
}

/// The list as the cache keeps it: the query's fingerprint, then each ticket's object id, one a
/// line.
fn snapshot(fingerprint: &str, items: &[Ticket]) -> String {
    let mut text = format!("{fingerprint}\n");
    for ticket in items {
        text.push_str(&ticket.id);
        text.push('\n');
    }
    text
}

/// The digest of `text`: 64-bit FNV-1a, as 16 lowercase hex digits, the same on every machine.
fn digest(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for byte in text.bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

fn is_digest(text: &str) -> bool {
    text.len() == 16 && text.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'))
}

/// Writes the list `text` into the cache `dir` under `digest`, and drops the oldest lists beyond
/// [`KEPT`]. A cache that cannot be written is left as it is: no answer needs it.
fn keep(dir: &Path, digest: &str, text: &str) {
    if fs::create_dir_all(dir).is_err() || fs::write(dir.join(digest), text).is_err() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    let mut lists: Vec<_> = entries
        .filter_map(Result::ok)
        .filter_map(|e| Some((e.metadata().ok()?.modified().ok()?, e.path())))
        .collect();
    if lists.len() > KEPT {
        lists.sort();
        for (_, path) in &lists[..lists.len() - KEPT] {
            let _ = fs::remove_file(path);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_digest_is_fnv_1a_of_the_text() {
        assert_eq!(digest(""), "cbf29ce484222325");
        assert_eq!(digest("a"), "af63dc4c8601ec8c");
    }
}

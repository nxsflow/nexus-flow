//! Mentions parsed on write (RFC 0002, "Mentions"): the keys a ticket's description, design,
//! completion criterion or closing comment, or a note on it, cites ([`keys_in`]), and the tickets
//! they link ([`cited`]), which the writing command adds to the ticket's `mentions` in its own
//! change. A key counts as a whole token, by the rule a commit title's key follows (NEX-118):
//! the character before it is no ASCII letter, digit, `_` or `.`, the one after it no ASCII
//! letter, digit or `_`, so `xka.1` cites no `ka.1`. A range `ka.13..ka.23` cites its two ends,
//! which the text writes, and nothing between them.
//!
//! A key links when a member of the space holds or held its tag, a removed member's record
//! included, and exactly one ticket of the space holds it: a key that names no ticket yet stays
//! text, and a later write of the same text links it; a key two tickets hold links neither, and
//! a ticket never mentions itself. A write only adds mentions, so editing a text never removes
//! one.

use std::collections::BTreeSet;

use nocentraldb::{ObjectId, Space, Value};

use super::keys::{Key, BY_KEY, TICKETS};
use super::TicketError;
use crate::derived::titles::{is_word, key_at};
use crate::id::SpaceId;
use crate::members::record;
use crate::members::tags::Tag;
use crate::opened::Opened;

/// The keys `text` cites, each once, in the order the text first writes them.
pub(super) fn keys_in(text: &str) -> Vec<Key> {
    let bytes = text.as_bytes();
    let mut keys = Vec::new();
    let mut push = |key: Key| {
        if !keys.contains(&key) {
            keys.push(key);
        }
    };
    let mut at = 0;
    while at < bytes.len() {
        let starts = at == 0 || !is_word(bytes[at - 1]) && bytes[at - 1] != b'.';
        if let Some((key, end)) = starts.then(|| key_at(bytes, at)).flatten() {
            push(key);
            at = end;
            if bytes[end..].starts_with(b"..") {
                if let Some((last, after)) = key_at(bytes, end + 2) {
                    push(last);
                    at = after;
                }
            }
            continue;
        }
        at += 1;
    }
    keys
}

/// The object ids of the tickets of the open space `id` (held as `space`) that the keys `texts`
/// cite link, without the ticket `of` that the texts belong to, when it exists already.
pub(super) async fn cited(
    opened: &Opened,
    id: &SpaceId,
    space: &Space,
    of: Option<ObjectId>,
    texts: &[&str],
) -> Result<Vec<ObjectId>, TicketError> {
    let mut keys: Vec<Key> = Vec::new();
    for key in texts.iter().flat_map(|text| keys_in(text)) {
        if !keys.contains(&key) {
            keys.push(key);
        }
    }
    if keys.is_empty() {
        return Ok(Vec::new());
    }
    let tags: BTreeSet<Tag> = record::tags(opened.db(), space)
        .await?
        .into_iter()
        .filter_map(|(_, tag)| tag)
        .collect();
    let mut linked = Vec::new();
    for key in keys.into_iter().filter(|key| tags.contains(&key.tag)) {
        let holders: Vec<ObjectId> = opened
            .find(
                id,
                TICKETS,
                BY_KEY,
                vec![Value::from(key.to_string().as_str())],
            )
            .await?
            .iter()
            .filter(|ticket| !ticket.deleted())
            .map(|ticket| ticket.id())
            .collect();
        if let [one] = holders.as_slice() {
            if Some(*one) != of && !linked.contains(one) {
                linked.push(*one);
            }
        }
    }
    Ok(linked)
}

/// The write that adds `ids` to a ticket's `mentions`, when there are any.
pub(super) fn added(ids: &[ObjectId]) -> Option<(&'static str, Value)> {
    (!ids.is_empty()).then(|| ("mentions", Value::add(ids.iter().copied())))
}

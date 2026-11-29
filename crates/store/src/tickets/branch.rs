//! A ticket's branch name (RFC 0002, "Ticket ids"): the key, a hyphen, and a slug of the title of
//! at most 40 characters, with no person in it, such as `ka.42-tickets-in-nocentraldb`.
//!
//! The slug is the title's words in lowercase, joined by `-`, as many as fit in 40 characters; a
//! first word longer than that is cut inside it. A word is a run of letters and digits; every
//! other character separates words. A Latin letter outside ASCII is folded to the ASCII letters
//! it is written with, such as `ö` to `o`, `ß` to `ss` and `Æ` to `ae`; any other letter or digit
//! outside ASCII is dropped without splitting its word. A title without a word gives the key
//! alone. The name is a function of the key and the title only, so it is the same on every
//! device.

use super::create::repository;
use super::keys::{self, TICKETS};
use super::summary::{shown_key, text};
use super::types::TicketBranch;
use super::TicketError;
use crate::opened::Opened;

/// The longest slug a branch name takes from a title, in characters.
pub const SLUG_MAX: usize = 40;

/// The branch name of the ticket with the key `key` and the title `title`.
pub fn branch_name(key: &str, title: &str) -> String {
    let slug = slug(title);
    if slug.is_empty() {
        key.to_owned()
    } else {
        format!("{key}-{slug}")
    }
}

/// The key and branch name of the ticket of the repository space of `opened` that `name` names,
/// by key or object id. The key is shown as the other ticket commands show it, so it names the
/// ticket again; the name carries the key as the ticket stores it, never the `~` suffix that
/// tells two tickets with one key apart, since git refuses a `~` in a branch name.
pub async fn branch(opened: &Opened, name: &str) -> Result<TicketBranch, TicketError> {
    let (space, _) = repository(opened)?;
    let id = keys::resolve(opened, &space, name).await?;
    let object = opened
        .get(&space, TICKETS, id)
        .await?
        .ok_or_else(|| TicketError::Database {
            message: format!("the ticket {id} is not in the local copy"),
        })?;
    let key = text(&object, "key")?.unwrap_or_default();
    let title = text(&object, "title")?.unwrap_or_default();
    Ok(TicketBranch {
        key: shown_key(opened, &space, &object).await?,
        branch: branch_name(&key, &title),
    })
}

/// The slug of `title`, empty when the title has no word.
fn slug(title: &str) -> String {
    let mut slug = String::new();
    for word in words(title) {
        if slug.is_empty() {
            slug = word.chars().take(SLUG_MAX).collect();
        } else if slug.len() + 1 + word.len() <= SLUG_MAX {
            slug.push('-');
            slug.push_str(&word);
        } else {
            break;
        }
    }
    slug
}

/// The words of `title`, in lowercase ASCII, none of them empty.
fn words(title: &str) -> Vec<String> {
    let mut words = Vec::new();
    let mut word = String::new();
    for c in title.chars() {
        if c.is_ascii_alphanumeric() {
            word.push(c.to_ascii_lowercase());
        } else if let Some(folded) = fold(c) {
            word.push_str(folded);
        } else if !c.is_alphanumeric() && !word.is_empty() {
            words.push(std::mem::take(&mut word));
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The lowercase ASCII letters the Latin letter `c` is written with, for the letters of Latin-1
/// and Latin Extended-A; `None` for every other character.
fn fold(c: char) -> Option<&'static str> {
    Some(match c {
        'À'..='Å' | 'à'..='å' | '\u{100}'..='\u{105}' => "a",
        'Æ' | 'æ' => "ae",
        'Ç' | 'ç' | '\u{106}'..='\u{10D}' => "c",
        'Ð' | 'ð' | '\u{10E}'..='\u{111}' => "d",
        'È'..='Ë' | 'è'..='ë' | '\u{112}'..='\u{11B}' => "e",
        '\u{11C}'..='\u{123}' => "g",
        '\u{124}'..='\u{127}' => "h",
        'Ì'..='Ï' | 'ì'..='ï' | '\u{128}'..='\u{131}' => "i",
        '\u{132}' | '\u{133}' => "ij",
        '\u{134}' | '\u{135}' => "j",
        '\u{136}'..='\u{138}' => "k",
        '\u{139}'..='\u{142}' => "l",
        'Ñ' | 'ñ' | '\u{143}'..='\u{14B}' => "n",
        'Ò'..='Ö' | 'Ø' | 'ò'..='ö' | 'ø' | '\u{14C}'..='\u{151}' => "o",
        '\u{152}' | '\u{153}' => "oe",
        '\u{154}'..='\u{159}' => "r",
        'ß' => "ss",
        '\u{15A}'..='\u{161}' | '\u{17F}' => "s",
        '\u{162}'..='\u{167}' => "t",
        'Þ' | 'þ' => "th",
        'Ù'..='Ü' | 'ù'..='ü' | '\u{168}'..='\u{173}' => "u",
        '\u{174}' | '\u{175}' => "w",
        'Ý' | 'ý' | 'ÿ' | '\u{176}'..='\u{178}' => "y",
        '\u{179}'..='\u{17E}' => "z",
        _ => return None,
    })
}

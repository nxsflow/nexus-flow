//! A ticket's branch name (RFC 0002, "Ticket ids"): the key, a hyphen, and a slug of the title of
//! at most 40 characters, with no person in it, such as `ka.42-tickets-in-nocentraldb`.

/// The longest slug a branch name takes from a title, in characters.
pub const SLUG_MAX: usize = 40;

/// The branch name of the ticket with the key `key` and the title `title`.
pub fn branch_name(key: &str, title: &str) -> String {
    let _ = (key, title);
    String::new()
}

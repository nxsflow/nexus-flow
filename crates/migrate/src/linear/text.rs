//! Linear identifiers and links in a ticket's text (NXS-427): the tokens such as `NXS-12` that
//! name an issue, the links into Linear, and the files uploaded to it.

/// Prefixes shaped like a team key that name no Linear team, such as `UTF-8`: the report does not
/// count them among the other teams' identifiers.
const NOT_TEAMS: &[&str] = &["UTF", "SHA", "ISO", "RFC", "HTTP", "TLS", "AES", "ES", "MD"];

/// Every token `<PREFIX>-<number>` in `text` that stands alone, with an upper-case prefix of two
/// to five letters, in the order they appear.
pub(super) fn identifiers(text: &str) -> Vec<(&str, u64)> {
    let bytes = text.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let starts = bytes[at].is_ascii_uppercase()
            && (at == 0 || !(bytes[at - 1].is_ascii_alphanumeric() || bytes[at - 1] == b'-'));
        if !starts {
            at += 1;
            continue;
        }
        let mut end = at;
        while end < bytes.len() && bytes[end].is_ascii_uppercase() {
            end += 1;
        }
        let prefix_len = end - at;
        if !(2..=5).contains(&prefix_len) || bytes.get(end) != Some(&b'-') {
            at = end.max(at + 1);
            continue;
        }
        let digits = end + 1;
        let mut stop = digits;
        while stop < bytes.len() && bytes[stop].is_ascii_digit() {
            stop += 1;
        }
        let alone = stop > digits
            && bytes[digits] != b'0'
            && !bytes.get(stop).is_some_and(|b| b.is_ascii_alphanumeric());
        if alone {
            if let Ok(number) = text[digits..stop].parse() {
                found.push((&text[at..end], number));
            }
        }
        at = stop.max(at + 1);
    }
    found
}

/// Whether `prefix` may be a Linear team's key.
pub(super) fn may_be_team(prefix: &str) -> bool {
    !NOT_TEAMS.contains(&prefix)
}

/// How many links into Linear `text` holds.
pub(super) fn linear_urls(text: &str) -> usize {
    text.matches("linear.app/").count() - uploads(text)
}

/// How many links to files uploaded to Linear `text` holds.
pub(super) fn uploads(text: &str) -> usize {
    text.matches("uploads.linear.app/").count()
}

#[cfg(test)]
mod tests {
    use super::identifiers;

    #[test]
    fn an_identifier_stands_alone() {
        assert_eq!(
            identifiers("NXS-1, (NEX-22) x/NOC-3/y aNXS-4 NXS-5a NXS-06 X-7 ABCDEF-8 NXS-"),
            [("NXS", 1), ("NEX", 22), ("NOC", 3)]
        );
    }
}

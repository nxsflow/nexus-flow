//! A factory text's version (RFC 0013, "The factory texts"): the first 16 hex digits of the
//! SHA-256 of the text rendered as Markdown with LF line endings. A role's is computed from its
//! `prime` block and its body together, in the form a role file and a proposal of a role take: the
//! block as front matter before the body.

use sha2::{Digest, Sha256};

/// The version of the Markdown `markdown`.
pub fn of_text(markdown: &str) -> String {
    let digest = Sha256::digest(markdown.replace("\r\n", "\n").as_bytes());
    digest[..8].iter().map(|b| format!("{b:02x}")).collect()
}

/// The version of a role with the `prime` block `prime` and the body `body`.
pub fn of_role(prime: &str, body: &str) -> String {
    of_text(&with_prime(prime, body))
}

/// A role's text as one Markdown document, as its role file holds it: the `prime` field, the YAML
/// of the front matter (`prime:` with its mapping), between `---` lines, then the body; the body
/// alone when the field is empty.
pub fn with_prime(prime: &str, body: &str) -> String {
    if prime.trim().is_empty() {
        return body.to_owned();
    }
    let prime = if prime.is_empty() || prime.ends_with('\n') {
        prime.to_owned()
    } else {
        format!("{prime}\n")
    };
    format!("---\n{prime}---\n\n{body}")
}

/// A role's text split into its `prime` field and its body: the inverse of [`with_prime`]. A
/// text without front matter has an empty field.
pub fn split_prime(markdown: &str) -> (String, String) {
    let Some(rest) = markdown.strip_prefix("---\n") else {
        return (String::new(), markdown.to_owned());
    };
    let (prime, body) = if let Some(body) = rest.strip_prefix("---\n") {
        ("", body)
    } else if let Some(end) = rest.find("\n---\n") {
        (&rest[..=end], &rest[end + 5..])
    } else {
        return (String::new(), markdown.to_owned());
    };
    (
        prime.to_owned(),
        body.strip_prefix('\n').unwrap_or(body).to_owned(),
    )
}

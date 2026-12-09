//! The raw notes of an alpha (NXS-358): every fragment since the previous alpha, as the body of
//! its GitHub prerelease.

use crate::fragments::Fragment;

/// The notes of an alpha whose previous alpha is `previous`, from its `fragments`.
pub fn render(_previous: Option<&str>, _fragments: &[Fragment]) -> String {
    String::new()
}

#[cfg(test)]
#[path = "alpha_notes_tests.rs"]
mod tests;

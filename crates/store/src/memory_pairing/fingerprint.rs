//! The account fingerprint as words, and the check of typed words against it (NXS-540): after a
//! pairing, the person types words of the new device's account fingerprint into a device they
//! already use, which tells whether they are its own account's.

use super::PairingError;
use crate::opened::Opened;

/// The fingerprint of the account `opened` holds, as its 32 words in order; `None` for a database
/// that holds no account, such as one waiting to be paired.
pub fn fingerprint_words(opened: &Opened) -> Option<Vec<String>> {
    let fingerprint = opened.db().account().fingerprint()?;
    Some(
        fingerprint
            .words()
            .iter()
            .map(|w| (*w).to_owned())
            .collect(),
    )
}

/// Whether every word is the word of `opened`'s account fingerprint at its position, counted from
/// 1; case and the spaces around a word do not matter. A database without an account matches no
/// words. Fewer than three words, a position given twice, or a position outside 1 to 32 is
/// [`PairingError::Invalid`]. The answer never says which word did not match.
pub fn fingerprint_words_match(
    opened: &Opened,
    words: &[(usize, &str)],
) -> Result<bool, PairingError> {
    Ok(opened.db().account().fingerprint_words_match(words)?)
}

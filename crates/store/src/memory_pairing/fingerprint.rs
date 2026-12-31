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

/// The fingerprint of a scanned invitation (NXS-685): what the device that shows it gives as
/// [`crate::memory::Invited`]'s `fingerprint` and `words`, for the person to compare on both
/// screens. NoCentralDB computes it; it needs no database.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InvitationFingerprint {
    /// Twelve blocks of five digits.
    pub fingerprint: String,
    /// The same fingerprint as its 32 words, in order.
    pub words: Vec<String>,
}

/// The fingerprint of the invitation `text`; the spaces around it do not matter. A text that is
/// no invitation is [`PairingError::Invalid`].
pub fn invitation_fingerprint(text: &str) -> Result<InvitationFingerprint, PairingError> {
    let invitation: nocentraldb::Invitation = text.trim().parse()?;
    let fingerprint = invitation.fingerprint();
    Ok(InvitationFingerprint {
        fingerprint: fingerprint.to_string(),
        words: fingerprint
            .words()
            .iter()
            .map(|w| (*w).to_owned())
            .collect(),
    })
}

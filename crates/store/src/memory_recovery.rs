//! The recovery code of an account the browser created (NXS-572; RFC 0012, "When the browser
//! creates the account"): the database [`crate::memory::open_browser`] opens for a name not
//! opened before creates an account, and with it the account's recovery code, which manufakt.io
//! shows after the run, as for an account it creates today. Its account space comes later, when
//! the database first pairs another device.
//!
//! [`recovery_code`] gives the code while the person has not confirmed they stored it: its twelve
//! words, and the two positions whose words the person types back to [`RecoveryCode::confirm`].
//! Once they match, the database forgets the code and keeps only the recovery key's public half,
//! and every later call gives `None` (NoCentralDB RFC 0010, "The recovery code"). A database
//! opened for pairing holds no code: the account's first device holds it.
//!
//! The words leave this module only through [`RecoveryCode::words`]: the code prints as
//! `RecoveryCode(redacted)`, and no error names a word.

use std::fmt;

use nocentraldb::{Error as SdkError, ErrorCode};

use crate::opened::Opened;

/// Why the code could not be read or confirmed.
#[derive(Debug)]
pub enum RecoveryError {
    /// A typed word does not match the code at its position; the message names the position,
    /// never a word. The database keeps the code, so the person may try again.
    WrongWord { message: String },
    /// The database failed.
    Database { message: String },
}

impl fmt::Display for RecoveryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RecoveryError::WrongWord { message } | RecoveryError::Database { message } => {
                f.write_str(message)
            }
        }
    }
}

impl std::error::Error for RecoveryError {}

impl From<SdkError> for RecoveryError {
    fn from(e: SdkError) -> Self {
        let message = e.to_string();
        match e.code() {
            ErrorCode::InvalidValue => RecoveryError::WrongWord { message },
            _ => RecoveryError::Database { message },
        }
    }
}

/// The account's recovery code, from [`recovery_code`]. It prints as `RecoveryCode(redacted)`, and
/// holds the database open while it lives.
pub struct RecoveryCode {
    code: nocentraldb::RecoveryCode,
}

impl fmt::Debug for RecoveryCode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("RecoveryCode(redacted)")
    }
}

impl RecoveryCode {
    /// The twelve words, from the BIP-39 English list, for the person to write down or keep in a
    /// password manager.
    pub fn words(&self) -> [&'static str; 12] {
        self.code.words()
    }

    /// The two positions, counted from 1 and in order, whose words the person types back to
    /// [`RecoveryCode::confirm`]. They stay the same for this code; the next [`recovery_code`]
    /// picks new ones.
    pub fn challenge(&self) -> [usize; 2] {
        self.code.challenge()
    }

    /// Confirms that the person stored the code, with the words typed back at the positions of
    /// [`RecoveryCode::challenge`], in that order; letter case and the spacing around a word do
    /// not matter. When both match, the database forgets the code. A word that does not match is
    /// [`RecoveryError::WrongWord`], and the database keeps the code.
    pub async fn confirm(&self, answers: [&str; 2]) -> Result<(), RecoveryError> {
        Ok(self.code.confirm(answers).await?)
    }
}

/// The recovery code of `opened`'s account while the person has not confirmed it, else `None`;
/// always `None` for a database opened for pairing.
pub async fn recovery_code(opened: &Opened) -> Result<Option<RecoveryCode>, RecoveryError> {
    let code = opened.db().account().recovery_code().await?;
    Ok(code.map(|code| RecoveryCode { code }))
}

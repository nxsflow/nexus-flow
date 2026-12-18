//! The kinds `code.confirm` rejects with (NXS-572), tested natively: a word that does not match
//! the code at its position is `invalid`, so the page asks again; a database that failed is
//! `other`.

use nexus_flow_browser::failure;
use nexus_flow_facade::{Error, RecoveryError};

#[test]
fn a_wrong_word_rejects_as_invalid_and_keeps_the_sdks_message() {
    let refused = failure(&Error::Recovery(RecoveryError::WrongWord {
        message: "the word at position 3 does not match".to_owned(),
    }));
    assert_eq!(refused.kind, "invalid");
    assert_eq!(refused.message, "the word at position 3 does not match");
}

#[test]
fn a_database_failure_rejects_as_other() {
    let failed = failure(&Error::Recovery(RecoveryError::Database {
        message: "what the SDK said".to_owned(),
    }));
    assert_eq!(failed.kind, "other");
}

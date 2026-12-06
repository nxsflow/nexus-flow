//! The role block of `nxs prime` (RFC 0003, "`nxs prime`"): run as a session, the role its own
//! role record in the repository space gives it (RFC 0001, "The role record"), the role file that
//! role names (RFC 0006, "The factory's files"), the ticket the record names, and that ticket's
//! key when the local copy holds it.
//!
//! The record is the only source of the role and the ticket: nothing here reads them from the
//! environment or a file. The device's member, a session without a record, and a session whose
//! record holds no role (one only `nxs member retag` wrote) have no role block, and read no file.
//!
//! With a role block, it reads the role file's `prime` block in the working tree
//! ([`prime_block`]): a valid block is `prime`, and a missing role file or an invalid block is
//! `role_file_error`, with no `prime`. An engine opened without a checkout has no working tree
//! and reads neither.

use super::prime_block::{self, PrimeBlock, RoleFileError};
use super::record::{self, Record};
use super::{MemberError, TicketRef};
use crate::opened::Opened;
use crate::tickets;

/// A session's role block, as `nxs prime` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRole {
    /// The record's role, such as `coder`.
    pub role: String,
    /// `factory/roles/<role>.md`, the file the role names.
    pub role_file: String,
    /// The ticket the record names; `None` when it names none.
    pub ticket: Option<TicketRef>,
    /// The key of that ticket, as `nxs ticket show` prints it, read from the local copy; `None`
    /// when the record names no ticket or the local copy does not hold it.
    pub ticket_key: Option<String>,
    /// The role file's `prime` block in the working tree; `None` when the file has none, or an
    /// invalid one.
    pub prime: Option<PrimeBlock>,
    /// Why the role file gave no `prime` block: it is missing from the working tree, or its block
    /// is invalid. `None` otherwise.
    pub role_file_error: Option<RoleFileError>,
}

/// The role block of the session `opened` runs as; `None` for the device's member, for a session
/// the repository space has no record of, and for a record without a role.
pub async fn session_role(opened: &Opened) -> Result<Option<SessionRole>, MemberError> {
    if opened.session().is_none() {
        return Ok(None);
    }
    let Some((_, Some(space))) = opened.spaces().first() else {
        return Ok(None);
    };
    let me = space
        .members()
        .list()
        .await?
        .into_iter()
        .find(|m| m.is_self);
    let Some(me) = me else {
        return Ok(None);
    };
    let record = record::read(opened.db(), space, me.id).await?;
    let Some((role, ticket)) = role_of(record) else {
        return Ok(None);
    };
    let ticket_key = match &ticket {
        Some(ticket) => {
            tickets::key_of(opened, ticket)
                .await
                .map_err(|e| MemberError::Database {
                    message: e.to_string(),
                })?
        }
        None => None,
    };
    let role_file = format!("factory/roles/{role}.md");
    let (prime, role_file_error) = match opened.checkout() {
        Some(checkout) => match prime_block::read(&checkout.path, &role_file) {
            Ok(prime) => (prime, None),
            Err(error) => (None, Some(error)),
        },
        None => (None, None),
    };
    Ok(Some(SessionRole {
        role_file,
        role,
        ticket,
        ticket_key,
        prime,
        role_file_error,
    }))
}

/// The role and ticket of `record`, when it has a role.
fn role_of(record: Option<Record>) -> Option<(String, Option<TicketRef>)> {
    let record = record?;
    Some((record.role?, record.ticket))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn no_record_and_a_record_without_a_role_give_no_role() {
        assert_eq!(role_of(None), None);
        let retagged = Record {
            role: None,
            ticket: None,
            tag: Some("ka".to_owned()),
        };
        assert_eq!(role_of(Some(retagged)), None);
    }

    #[test]
    fn a_record_with_a_role_gives_its_role_and_ticket() {
        let ticket: TicketRef = "00112233445566778899aabbccddeeff/ffeeddccbbaa99887766554433221100"
            .parse()
            .unwrap();
        let record = Record {
            role: Some("coder".to_owned()),
            ticket: Some(ticket),
            tag: None,
        };
        assert_eq!(
            role_of(Some(record)),
            Some(("coder".to_owned(), Some(ticket)))
        );
    }
}

//! The role block of `nxs prime` (RFC 0003, "`nxs prime`"): run as a session, the role its own
//! role record in its ad-hoc space gives it (RFC 0001, "The role record"; NXS-342), never the
//! copy in the repository space, the role file that
//! role names (RFC 0006, "The factory's files"), the ticket the record names, and that ticket's
//! key when the local copy holds it.
//!
//! The record is the only source of the role and the ticket: nothing here reads them from the
//! environment or a file. The device's member, a session without a record, and a session whose
//! record holds no role (one only `nxs member retag` wrote) have no role block, and read no file.
//!
//! With a role block, it reads the role's text where [`prime::role`] reads it: from pm's newest
//! copy in the session's ad-hoc space once that space holds a copy of FACTORY, from the factory
//! space for a member that holds it once it holds a FACTORY, else from the role file in the
//! working tree. A valid `prime` block is `prime`, and a missing role or an invalid block is
//! `role_error`, with no `prime`. An engine opened without a checkout reads no file.

use super::ad_hoc;
use super::prime_block::{PrimeBlock, RoleError};
use super::record::Record;
use super::{MemberError, TicketRef};
use crate::factory::prime::{self, Source};
use crate::opened::Opened;
use crate::tickets;

/// A session's role block, as `nxs prime` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionRole {
    /// The record's role, such as `coder`.
    pub role: String,
    /// The ticket the record names; `None` when it names none.
    pub ticket: Option<TicketRef>,
    /// The key of that ticket, as `nxs ticket show` prints it, read from the local copy; `None`
    /// when the record names no ticket or the local copy does not hold it.
    pub ticket_key: Option<String>,
    /// Where the role's text was read from: the factory space, pm's copies or the files.
    pub role_source: Source,
    /// The role's version, from its `prime` block and its body; `None` when it is missing.
    pub role_version: Option<String>,
    /// The role's body, without its `prime` block; `None` when it is missing.
    pub role_text: Option<String>,
    /// The role's `prime` block; `None` when the role has none, or an invalid one.
    pub prime: Option<PrimeBlock>,
    /// Why the role gave no `prime` block: it is missing, or its block is invalid. `None`
    /// otherwise.
    pub role_error: Option<RoleError>,
}

/// The role block of the session `opened` runs as; `None` for the device's member, for a session
/// with no record in an ad-hoc space where it is a reader, and for a record without a role.
pub async fn session_role(opened: &Opened) -> Result<Option<SessionRole>, MemberError> {
    if opened.session().is_none() {
        return Ok(None);
    }
    let record = ad_hoc::own_record(opened).await?;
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
    let text = prime::role(opened, &role)
        .await
        .map_err(|e| MemberError::Database {
            message: e.to_string(),
        })?;
    let (prime, role_error) = match text.prime {
        Ok(prime) => (prime, None),
        Err(error) => (None, Some(error)),
    };
    Ok(Some(SessionRole {
        role,
        ticket,
        ticket_key,
        role_source: text.source,
        role_version: text.version,
        role_text: text.body,
        prime,
        role_error,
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

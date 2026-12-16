//! The pairing by two typed words (NXS-535; RFC 0012, "Without a browser on this machine"; RFC
//! 0001, "Pairing through the relay"): a database opened for pairing posts a request to the
//! account's pairing mailbox and shows its 32 words ([`request_pairing`]); a device of the account
//! follows the mailbox ([`follow`]), lists the open requests ([`open_requests`]) and accepts one
//! with the two words the person types at the positions it asks for, or declines it.
//!
//! Accepting pairs the requesting member into the account; NoCentralDB adds a new device as admin
//! wherever the accepting device is admin. This writes no `spaceMember` record: the device that
//! joins, `nxs`, writes its own (RFC 0012, "Leg 2: the pairing").

use std::fmt;
use std::pin::Pin;

use futures_core::Stream;
use nocentraldb::{IncomingPairing, PairKind, PairingRequest};

use super::PairingError;
use crate::opened::Opened;

/// A pairing request this database posted, from [`request_pairing`]. It lives in this process
/// only.
pub struct Requested {
    request: PairingRequest,
    words: Vec<String>,
    fingerprint: String,
    until: String,
}

impl fmt::Debug for Requested {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Requested")
            .field("fingerprint", &self.fingerprint)
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl Requested {
    /// The request's fingerprint as 32 words, in order: the page shows them in eight blocks of
    /// four, and the person types the two a device of the account asks for.
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// The request's fingerprint as 60 digits in twelve blocks of five, as the accepting device
    /// shows it.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// When the request lapses, by the relay's clock: 10 minutes after the relay accepted it.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// Waits until a device of the account answered, and completes the pairing on acceptance: the
    /// database is then a device of that account. A declined request is
    /// [`PairingError::Declined`], one that lapsed or was withdrawn [`PairingError::Expired`].
    pub async fn completed(&self) -> Result<(), PairingError> {
        self.request.completed().await?;
        Ok(())
    }

    /// Withdraws the request: the relay deletes it, the account's devices stop showing it, and
    /// [`Requested::completed`] fails with [`PairingError::Expired`].
    pub async fn withdraw(&self) -> Result<(), PairingError> {
        Ok(self.request.withdraw().await?)
    }
}

/// Asks the account `identity`, 64 hex digits, to pair `opened`'s database, opened for pairing,
/// through the account's pairing mailbox at the relay. An identity that is not is
/// [`PairingError::Invalid`]; a database already of an account, or whose request or wait is still
/// open, is [`PairingError::NotAllowed`]; a relay that holds no mailbox for the account is
/// [`PairingError::NoMailbox`]. While the relay cannot be reached, it waits for it.
pub async fn request_pairing(opened: &Opened, identity: &str) -> Result<Requested, PairingError> {
    opened.db().sync().resume().await;
    let request = opened.db().account().request_pairing(identity).await?;
    Ok(Requested {
        words: request
            .fingerprint_words()
            .iter()
            .map(|w| (*w).to_owned())
            .collect(),
        fingerprint: request.fingerprint().to_string(),
        until: request.until().to_string(),
        request,
    })
}

/// The account's pairing mailbox, followed while this is held: the relay sends this device the
/// open requests, and [`open_requests`] lists them.
pub struct Following {
    _stream: Pin<Box<dyn Stream<Item = Vec<IncomingPairing>> + Unpin>>,
}

impl fmt::Debug for Following {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Following").finish_non_exhaustive()
    }
}

/// Follows the account's pairing mailbox from `opened`'s database, a device of the account, and
/// resumes its sync. A database that holds no account key, such as one waiting to be paired, is
/// [`PairingError::NotAllowed`].
pub async fn follow(opened: &Opened) -> Result<Following, PairingError> {
    let stream = Box::pin(opened.db().account().pairing_requests()?.subscribe());
    opened.db().sync().resume().await;
    Ok(Following { _stream: stream })
}

/// The open requests `opened`'s database last received while it follows the mailbox, oldest
/// first, each with two positions picked anew.
pub fn open_requests(opened: &Opened) -> Result<Vec<Incoming>, PairingError> {
    Ok(opened
        .db()
        .account()
        .pairing_requests()?
        .current()
        .into_iter()
        .map(Incoming::new)
        .collect())
}

/// One open request, as a device of the account shows it.
pub struct Incoming {
    incoming: IncomingPairing,
    fingerprint: String,
    member: String,
    posted_at: String,
    until: String,
}

impl fmt::Debug for Incoming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Incoming")
            .field("kind", &self.kind())
            .field("fingerprint", &self.fingerprint)
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl Incoming {
    fn new(incoming: IncomingPairing) -> Incoming {
        Incoming {
            fingerprint: incoming.fingerprint().to_string(),
            member: incoming.member_id().to_string(),
            posted_at: incoming.posted_at().to_string(),
            until: incoming.until().to_string(),
            incoming,
        }
    }

    /// `device` for a new device of the person, `agent` for a pm session.
    pub fn kind(&self) -> &'static str {
        match self.incoming.kind() {
            PairKind::Device => "device",
            PairKind::Agent => "agent",
        }
    }

    /// The requesting member's fingerprint as 60 digits in twelve blocks of five, never its
    /// words: the person types two words from the requesting side's screen.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// The requesting member's id, 64 hex digits.
    pub fn member(&self) -> &str {
        &self.member
    }

    /// When the relay took the request, by its clock.
    pub fn posted_at(&self) -> &str {
        &self.posted_at
    }

    /// When the request lapses, by the relay's clock.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// The two positions, counted from 1 and in order, whose words the person types to accept.
    pub fn challenge(&self) -> [usize; 2] {
        self.incoming.challenge()
    }

    /// Accepts the request with the words the person typed at its two positions, in order, and
    /// pairs the requesting member into the account. A word that does not match is
    /// [`PairingError::Invalid`] and leaves the request open; a request no longer open is
    /// [`PairingError::Expired`].
    pub async fn accept(&self, words: [&str; 2]) -> Result<(), PairingError> {
        self.incoming.accept(words).await?;
        Ok(())
    }

    /// Declines the request, which tells the requesting side.
    pub async fn decline(&self) -> Result<(), PairingError> {
        Ok(self.incoming.decline().await?)
    }
}

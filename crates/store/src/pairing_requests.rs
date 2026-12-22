//! The account's pairing requests on a device of the account (RFC 0001, "Pairing through the
//! relay"; RFC 0011, "The person accepts"; NoCentralDB RFC 0019): what `nxs member requests` and
//! `Engine::pairing_requests` show and answer. A request comes from a new device of the person
//! or from a pm session, through the account's pairing mailbox at the relay; both are answered
//! here alike.
//!
//! [`follow`] follows the mailbox (`PairingRequests::subscribe`) while the handle it returns is
//! held, and waits until the device's sync has caught up. Each list of the open requests carries
//! two positions the SDK picked anew (`IncomingPairing::challenge`), and a request is accepted
//! only with the words at those positions, through the request object of that same list.
//!
//! Accepting a new device's request pairs it as `nxs device pair` does: NoCentralDB adds it, as
//! admin, to every space where this device is an admin, and this device writes its `spaceMember`
//! record there with its own role (`crate::members::paired`). Accepting a session's request pairs
//! it as an agent, which joins no space by it: the device adds pm with `nxs member add`.

use std::fmt;
use std::pin::Pin;
use std::time::Duration;

use futures_core::Stream;
use nocentraldb::{Error as SdkError, ErrorCode, IncomingPairing, PairKind};

use crate::clock::{self, Instant};
use crate::members::{self, MemberError};
use crate::opened::Opened;
use crate::sync::{self, SyncError};

/// How long the list waits, once the sync has caught up, for the requests the relay sends when
/// the device starts following the mailbox: the SDK says nothing when the follow is confirmed.
const SETTLE: Duration = Duration::from_secs(1);

/// Whether a person's device or an agent asks.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PairingKind {
    /// A new device of the person.
    Device,
    /// A pm session.
    Agent,
}

impl PairingKind {
    /// The kind as `nxs member requests` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            PairingKind::Device => "device",
            PairingKind::Agent => "agent",
        }
    }
}

/// What became of a request this device answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnswerState {
    Paired,
    Declined,
}

impl AnswerState {
    /// The state as `nxs member requests` prints it.
    pub fn as_str(self) -> &'static str {
        match self {
            AnswerState::Paired => "paired",
            AnswerState::Declined => "declined",
        }
    }
}

/// A request this device answered, as `nxs member requests` prints it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Answered {
    /// The paired member's id, 64 hex digits, when a space this device holds gained it: a new
    /// device that became admin where this device is one. `None` for a session, which joins no
    /// space by its pairing, and for a declined request.
    pub member: Option<String>,
    pub kind: PairingKind,
    /// The request's fingerprint, as [`PairingRequest::fingerprint`] gives it.
    pub fingerprint: String,
    pub state: AnswerState,
}

/// One open request, as this device shows it.
pub struct PairingRequest {
    incoming: IncomingPairing,
    fingerprint: String,
    posted_at: String,
    until: String,
}

impl fmt::Debug for PairingRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairingRequest")
            .field("kind", &self.kind())
            .field("fingerprint", &self.fingerprint)
            .field("posted_at", &self.posted_at)
            .field("until", &self.until)
            .finish()
    }
}

impl PairingRequest {
    fn new(incoming: IncomingPairing) -> PairingRequest {
        PairingRequest {
            fingerprint: incoming.fingerprint().to_string(),
            posted_at: rfc3339(incoming.posted_at().as_millis()),
            until: rfc3339(incoming.until().as_millis()),
            incoming,
        }
    }

    /// Whether a person's device or an agent asks.
    pub fn kind(&self) -> PairingKind {
        match self.incoming.kind() {
            PairKind::Device => PairingKind::Device,
            PairKind::Agent => PairingKind::Agent,
        }
    }

    /// The asking member's fingerprint as 60 digits in twelve blocks of five, never its words:
    /// the person types two words from the asking side's screen (NOC-607).
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// When the relay accepted the request, in RFC 3339, by the relay's clock.
    pub fn posted_at(&self) -> &str {
        &self.posted_at
    }

    /// When the request lapses, in RFC 3339, by the relay's clock.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// The two positions, counted from 1 and in order, whose fingerprint words the person types
    /// to accept this request.
    pub fn challenge(&self) -> [usize; 2] {
        self.incoming.challenge()
    }

    fn answered(&self, member: Option<String>, state: AnswerState) -> Answered {
        Answered {
            member,
            kind: self.kind(),
            fingerprint: self.fingerprint.clone(),
            state,
        }
    }
}

/// The account's pairing mailbox, followed while this is held.
pub struct PairingRequests<'a> {
    opened: &'a Opened,
    _following: Pin<Box<dyn Stream<Item = Vec<IncomingPairing>> + Unpin>>,
}

impl fmt::Debug for PairingRequests<'_> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairingRequests").finish_non_exhaustive()
    }
}

/// Why the requests could not be followed or answered.
#[derive(Debug)]
pub enum PairingRequestsError {
    /// NoCentralDB lets this database follow no mailbox: it holds no account key (an agent, a
    /// session, or a device waiting to be paired), or it syncs with no relay.
    NotAllowed { message: String },
    /// A typed word does not match; the message names its position, never a word, and the
    /// request stays open.
    WrongWord { message: String },
    /// The request is no longer open: it lapsed, was withdrawn, or another device answered it.
    Expired,
    /// The device's sync did not catch up.
    Sync(SyncError),
    /// The database failed.
    Database { message: String },
}

impl fmt::Display for PairingRequestsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairingRequestsError::NotAllowed { message } => f.write_str(message),
            PairingRequestsError::WrongWord { message } => f.write_str(message),
            PairingRequestsError::Expired => f.write_str(
                "the pairing request is no longer open: it lapsed, was withdrawn, or another device answered it",
            ),
            PairingRequestsError::Sync(e) => e.fmt(f),
            PairingRequestsError::Database { message } => f.write_str(message),
        }
    }
}

impl std::error::Error for PairingRequestsError {}

impl From<SdkError> for PairingRequestsError {
    fn from(e: SdkError) -> Self {
        let message = e.to_string();
        match e.code() {
            ErrorCode::NotAllowed => PairingRequestsError::NotAllowed { message },
            ErrorCode::InvalidValue => PairingRequestsError::WrongWord { message },
            ErrorCode::PairingExpired => PairingRequestsError::Expired,
            _ => PairingRequestsError::Database { message },
        }
    }
}

impl From<MemberError> for PairingRequestsError {
    fn from(e: MemberError) -> Self {
        PairingRequestsError::Database {
            message: e.to_string(),
        }
    }
}

/// Follows the account's pairing mailbox from the database `opened`, and waits, within
/// `timeout`, until its sync has caught up. A database that holds no account key, or syncs with
/// no relay, is refused with [`PairingRequestsError::NotAllowed`] before anything waits.
pub async fn follow(
    opened: &mut Opened,
    timeout: Option<Duration>,
) -> Result<PairingRequests<'_>, PairingRequestsError> {
    let following = Box::pin(opened.db().account().pairing_requests()?.subscribe());
    sync::wait(opened, timeout)
        .await
        .map_err(PairingRequestsError::Sync)?;
    let requests = PairingRequests {
        opened: &*opened,
        _following: following,
    };
    let settled = Instant::now();
    while requests.open().is_empty() && settled.elapsed() < SETTLE {
        clock::sleep(sync::POLL).await;
    }
    Ok(requests)
}

impl PairingRequests<'_> {
    /// The open requests as the device last received them, oldest first, each with two
    /// positions picked anew.
    pub fn open(&self) -> Vec<PairingRequest> {
        match self.opened.db().account().pairing_requests() {
            Ok(requests) => requests
                .current()
                .into_iter()
                .map(PairingRequest::new)
                .collect(),
            Err(_) => Vec::new(),
        }
    }

    /// Accepts `request` with the words the person typed at its two positions, in order: a new
    /// device is paired and its `spaceMember` records written, a session is paired as an agent.
    pub async fn accept(
        &self,
        request: &PairingRequest,
        words: [&str; 2],
    ) -> Result<Answered, PairingRequestsError> {
        let device = request.kind() == PairingKind::Device;
        let before = match device {
            true => Some(members::paired::before(self.opened).await?),
            false => None,
        };
        request.incoming.accept(words).await?;
        let member = match before {
            Some(before) => {
                members::paired::write(self.opened, &before, request.incoming.member_id()).await?
            }
            None => None,
        };
        Ok(request.answered(member.map(|m| m.to_string()), AnswerState::Paired))
    }

    /// Declines `request`, which tells the asking side.
    pub async fn decline(
        &self,
        request: &PairingRequest,
    ) -> Result<Answered, PairingRequestsError> {
        request.incoming.decline().await?;
        Ok(request.answered(None, AnswerState::Declined))
    }
}

/// `millis` since the Unix epoch, in RFC 3339 to the second.
fn rfc3339(millis: i64) -> String {
    jiff::Timestamp::from_second(millis.div_euclid(1000))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

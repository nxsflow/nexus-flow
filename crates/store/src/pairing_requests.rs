//! The account's pairing requests on a device of the account (RFC 0001, "Pairing through the
//! relay"; RFC 0011, "The person accepts"; NoCentralDB RFC 0019): what `nxs member requests` and
//! `Engine::pairing_requests` show and answer. A request comes from a new device of the person
//! or from a pm session, through the account's pairing mailbox at the relay; both are answered
//! here alike.
//!
//! [`follow`] follows the mailbox (`PairingRequests::subscribe`) while the handle it returns is
//! held, and waits until the device's sync has caught up. A request is challenged
//! ([`PairingRequest::challenge`]), which draws two positions that the asking side then shows its
//! words at, and accepted only with those two words, through the same request object, by the
//! device that challenged it (NoCentralDB 0.7, NXS-578).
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

use crate::challenge::{Answering, Refusal, TRIES};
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
    /// The asking member's id, 64 hex digits, as [`PairingRequest::member`] gives it.
    pub member: String,
    pub kind: PairingKind,
    pub state: AnswerState,
}

/// One open request, as this device shows it.
pub struct PairingRequest {
    answering: Answering,
    member: String,
    posted_at: String,
    until: String,
}

impl fmt::Debug for PairingRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("PairingRequest")
            .field("kind", &self.kind())
            .field("member", &self.member)
            .field("posted_at", &self.posted_at)
            .field("until", &self.until)
            .finish()
    }
}

impl PairingRequest {
    fn new(incoming: IncomingPairing) -> PairingRequest {
        PairingRequest {
            member: incoming.member_id().to_string(),
            posted_at: rfc3339(incoming.posted_at().as_millis()),
            until: rfc3339(incoming.until().as_millis()),
            answering: Answering::new(incoming),
        }
    }

    fn incoming(&self) -> &IncomingPairing {
        self.answering.incoming()
    }

    /// Whether a person's device or an agent asks.
    pub fn kind(&self) -> PairingKind {
        match self.incoming().kind() {
            PairKind::Device => PairingKind::Device,
            PairKind::Agent => PairingKind::Agent,
        }
    }

    /// The asking member's id, 64 hex digits: the id it has in a space once it is added. The
    /// person types two words from the asking side's screen, never compares a fingerprint
    /// (NOC-607).
    pub fn member(&self) -> &str {
        &self.member
    }

    /// When the relay accepted the request, in RFC 3339, by the relay's clock.
    pub fn posted_at(&self) -> &str {
        &self.posted_at
    }

    /// When the request lapses, in RFC 3339, by the relay's clock.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// Challenges the request: draws two positions, counted from 1 and in order, sends them to
    /// the relay, and gives them once it took them. The asking side then shows its words at them,
    /// and only this device may answer. A request with positions already, another device's or
    /// this one's, or no longer open is [`PairingRequestsError::NotWaiting`].
    pub async fn challenge(&self) -> Result<[usize; 2], PairingRequestsError> {
        Ok(self.answering.challenge().await?)
    }

    fn answered(&self, state: AnswerState) -> Answered {
        Answered {
            member: self.member.clone(),
            kind: self.kind(),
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
    /// A typed word does not match: its position, when NoCentralDB named which, and how many pairs
    /// of words the request still takes; never a word. The request stays open.
    WrongWord {
        message: String,
        position: Option<usize>,
        tries_left: u8,
    },
    /// The request is past its `until`.
    Lapsed,
    /// The request waits no more for this device: it was withdrawn or answered, another device
    /// challenged it, or this device has not challenged it yet.
    NotWaiting { message: String },
    /// The request was declined: the third pair of words did not match.
    Declined,
    /// The device's sync did not catch up.
    Sync(SyncError),
    /// The database failed.
    Database { message: String },
}

impl fmt::Display for PairingRequestsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairingRequestsError::NotAllowed { message } => f.write_str(message),
            PairingRequestsError::WrongWord {
                message,
                tries_left,
                ..
            } => write!(f, "{message} ({tries_left} of {TRIES} tries left)"),
            PairingRequestsError::Lapsed => f.write_str("the pairing request lapsed"),
            PairingRequestsError::NotWaiting { message } => write!(
                f,
                "the pairing request waits no more for this device: {message}"
            ),
            PairingRequestsError::Declined => f.write_str(
                "the third pair of words did not match, so this device declined the request",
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
            _ => PairingRequestsError::Database { message },
        }
    }
}

impl From<Refusal> for PairingRequestsError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Lapsed => PairingRequestsError::Lapsed,
            Refusal::Withdrawn => PairingRequestsError::NotWaiting {
                message: "it was withdrawn".to_owned(),
            },
            Refusal::NotWaiting { message } => PairingRequestsError::NotWaiting { message },
            Refusal::Declined => PairingRequestsError::Declined,
            Refusal::WrongWord {
                message,
                position,
                tries_left,
            } => PairingRequestsError::WrongWord {
                message,
                position,
                tries_left,
            },
            Refusal::Sdk(e) => PairingRequestsError::from(e),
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
    /// The open requests as the device last received them, oldest first. A request another device
    /// challenged leaves the list.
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

    /// Accepts `request`, which this device challenged, with the words the person typed from the
    /// asking side's screen, in order: a new device is paired and its `spaceMember` records
    /// written, a session is paired as an agent. A wrong word is
    /// [`PairingRequestsError::WrongWord`] and leaves the request open for another try, until the
    /// third pair declines it.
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
        request.answering.accept(words).await?;
        if let Some(before) = before {
            members::paired::write(self.opened, &before, request.incoming().member_id()).await?;
        }
        Ok(request.answered(AnswerState::Paired))
    }

    /// Declines `request`, also before it was challenged, which tells the asking side.
    pub async fn decline(
        &self,
        request: &PairingRequest,
    ) -> Result<Answered, PairingRequestsError> {
        request.answering.decline().await?;
        Ok(request.answered(AnswerState::Declined))
    }
}

/// `millis` since the Unix epoch, in RFC 3339 to the second.
fn rfc3339(millis: i64) -> String {
    jiff::Timestamp::from_second(millis.div_euclid(1000))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

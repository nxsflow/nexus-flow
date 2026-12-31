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
//! record there with its own role (`crate::members::paired`). Accepting a pm session's request
//! pairs it as an agent and adds it to its spaces in the same accept, as `nxs member add --role pm`
//! adds it from its invitation: admin of the repository space, writer of the coordination space,
//! reader of the ad-hoc space this device creates for it, with its `spaceMember` record in each
//! (`crate::members::session`; RFC 0011, "pm joins its spaces"; NoCentralDB NOC-1004). Where the
//! working tree has no `factory/roles/pm.md`, the session is paired as an agent alone and the
//! device adds it with `nxs member add`.

use std::fmt;
use std::pin::Pin;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use futures_core::Stream;
use nocentraldb::{Error as SdkError, ErrorCode, IncomingPairing, PairKind};

use crate::challenge::{self, Answering, Closed, Refusal};
use crate::clock::{self, Instant};
use crate::id::SpaceId;
use crate::members::session::{self, Prepared};
use crate::members::{self, MemberError};
use crate::memory::CaughtUpError;
use crate::opened::Opened;
use crate::pairing_catch_up;
use crate::pairing_confirmed::{self, Confirmation};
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
    /// The spaces the accept added a session to, in order; empty for a device, which NoCentralDB
    /// adds to the spaces where this device is an admin, and for a request declined.
    pub spaces: Vec<SpaceId>,
    /// What of the accept's changes the relay had not confirmed when it returned (NXS-686);
    /// nothing for a request declined.
    pub confirmation: Confirmation,
}

/// The nexus-flow role of a session that asks to be paired through the relay: pm, which certifies
/// the role sessions itself (RFC 0011).
pub const SESSION_ROLE: &str = "pm";

/// One open request, as this device shows it.
pub struct PairingRequest {
    answering: Answering,
    /// A session's spaces, prepared at its first accept and kept for the tries after a wrong word,
    /// so that its ad-hoc space is created once.
    prepared: Mutex<Option<Arc<Option<Prepared>>>>,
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
            prepared: Mutex::new(None),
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

    /// The spaces of a session's request, prepared once ([`session::prepare`]).
    async fn prepared(&self, opened: &Opened) -> Result<Arc<Option<Prepared>>, MemberError> {
        let kept = self
            .prepared
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .clone();
        if let Some(kept) = kept {
            return Ok(kept);
        }
        let prepared = Arc::new(session::prepare(opened, SESSION_ROLE).await?);
        *self.prepared.lock().unwrap_or_else(|e| e.into_inner()) = Some(Arc::clone(&prepared));
        Ok(prepared)
    }

    fn answered(&self, state: AnswerState, spaces: Vec<SpaceId>) -> Answered {
        Answered {
            member: self.member.clone(),
            kind: self.kind(),
            state,
            spaces,
            confirmation: Confirmation::default(),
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
    /// The request lapsed after 10 minutes.
    Lapsed,
    /// The side that asked withdrew the request.
    Withdrawn,
    /// Another device of the account answered, declined or challenged the request.
    Answered,
    /// The request waits no more for this device: another device challenged it, or this device
    /// has not challenged it yet.
    NotWaiting { message: String },
    /// The request was declined: the third pair of words did not match.
    Declined,
    /// The device's sync did not catch up.
    Sync(SyncError),
    /// The device did not catch up on the account's spaces before it accepted a device's request
    /// (NXS-630), within [`crate::pairing_catch_up::CATCH_UP`]: nothing was answered, and the
    /// request stays open.
    NotCaughtUp(CaughtUpError),
    /// The database failed.
    Database { message: String },
}

impl fmt::Display for PairingRequestsError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairingRequestsError::NotAllowed { message } => f.write_str(message),
            PairingRequestsError::WrongWord {
                message,
                position,
                tries_left,
            } => f.write_str(&challenge::wrong_word(message, *position, *tries_left)),
            PairingRequestsError::Lapsed => write!(f, "{}", Closed::Lapsed),
            PairingRequestsError::Withdrawn => write!(f, "{}", Closed::Withdrawn),
            PairingRequestsError::Answered => write!(f, "{}", Closed::Answered),
            PairingRequestsError::NotWaiting { message } => write!(
                f,
                "the pairing request waits no more for this device: {message}"
            ),
            PairingRequestsError::Declined => f.write_str(
                "the third pair of words did not match, so this device declined the request",
            ),
            PairingRequestsError::Sync(e) => e.fmt(f),
            PairingRequestsError::NotCaughtUp(e) => f.write_str(&pairing_catch_up::refusal(e)),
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
            Refusal::Withdrawn => PairingRequestsError::Withdrawn,
            Refusal::Answered => PairingRequestsError::Answered,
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
        let message = e.to_string();
        match e {
            MemberError::NotAdmin { .. } | MemberError::NotAllowed { .. } => {
                PairingRequestsError::NotAllowed { message }
            }
            _ => PairingRequestsError::Database { message },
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
    /// written, once this device caught up on the account's spaces, so the new device joins every
    /// one of them in the pairing (NXS-630; [`PairingRequestsError::NotCaughtUp`] when it does
    /// not in time, with nothing answered); a pm session is paired as an agent and added to its spaces, with its records, as
    /// `nxs member add --role pm` adds it, where the working tree has pm's role file, and paired as
    /// an agent alone otherwise. A wrong word is
    /// [`PairingRequestsError::WrongWord`] and leaves the request open for another try, until the
    /// third pair declines it.
    pub async fn accept(
        &self,
        request: &PairingRequest,
        words: [&str; 2],
    ) -> Result<Answered, PairingRequestsError> {
        let member = request.incoming().member_id();
        if request.kind() == PairingKind::Device {
            pairing_catch_up::caught_up(self.opened, pairing_catch_up::CATCH_UP)
                .await
                .map_err(PairingRequestsError::NotCaughtUp)?;
            let before = members::paired::before(self.opened).await?;
            request.answering.accept(words).await?;
            members::paired::write(self.opened, &before, member).await?;
            return Ok(self
                .confirmed(request.answered(AnswerState::Paired, Vec::new()))
                .await);
        }
        let prepared = request.prepared(self.opened).await?;
        let Some(prepared) = prepared.as_ref() else {
            request.answering.accept(words).await?;
            return Ok(self
                .confirmed(request.answered(AnswerState::Paired, Vec::new()))
                .await);
        };
        let added = request
            .answering
            .accept_into(words, &prepared.spaces())
            .await?;
        prepared.record(self.opened, member, None).await?;
        Ok(self
            .confirmed(request.answered(AnswerState::Paired, added))
            .await)
    }

    /// `answered`, once the relay confirmed what the accept wrote, or the wait for it ended
    /// ([`pairing_confirmed`]).
    async fn confirmed(&self, mut answered: Answered) -> Answered {
        answered.confirmation = pairing_confirmed::after_pairing(self.opened).await;
        answered
    }

    /// Prepares the spaces a pm session's `request` is accepted into, before it is challenged, so
    /// that what refuses them refuses before the person types a word: this device is no admin of a
    /// space pm belongs in, one is not held, or no tag is free. It creates the session's ad-hoc
    /// space once, for every try. Nothing for a device's request, or where the working tree has no
    /// role file for pm; [`PairingRequests::accept`] prepares the spaces itself when this was not
    /// called.
    pub async fn prepare(&self, request: &PairingRequest) -> Result<(), PairingRequestsError> {
        if request.kind() == PairingKind::Agent {
            request.prepared(self.opened).await?;
        }
        Ok(())
    }

    /// Declines `request`, also before it was challenged, which tells the asking side.
    pub async fn decline(
        &self,
        request: &PairingRequest,
    ) -> Result<Answered, PairingRequestsError> {
        request.answering.decline().await?;
        Ok(request.answered(AnswerState::Declined, Vec::new()))
    }
}

/// `millis` since the Unix epoch, in RFC 3339 to the second.
fn rfc3339(millis: i64) -> String {
    jiff::Timestamp::from_second(millis.div_euclid(1000))
        .map(|t| t.to_string())
        .unwrap_or_default()
}

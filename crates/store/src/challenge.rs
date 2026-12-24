//! Pairing by two typed words, as NoCentralDB 0.7 has it (its RFC 0019, "The challenge"; NXS-578):
//! the account's device challenges a request, which draws two positions of the new member's 32
//! fingerprint words; the new member shows its words at those positions, and the person types
//! them into the device that challenged. Only that device may answer, up to three pairs of words:
//! the third that does not match declines the request.
//!
//! [`Answering`] is the device's side of one request, shared by `nxs member requests`
//! (`crate::pairing_requests`) and the browser package (`crate::memory_pairing`). It keeps the
//! positions it drew and counts the wrong answers given through it, so that a wrong word names its
//! position and the tries left, never a word. [`Challenge`] is the new member's side: the two
//! positions and its words at them.

use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::Mutex;

use nocentraldb::{Error as SdkError, ErrorCode, IncomingPairing, PairingChallenge, Role};

use crate::id::SpaceId;

use crate::clock;

/// How many pairs of words NoCentralDB takes before it declines a request.
pub const TRIES: u8 = 3;

/// The challenge a new member shows: the two positions a device of the account drew, counted from
/// 1 and in increasing order, and the member's fingerprint words at them, in that order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    pub positions: [usize; 2],
    pub words: [String; 2],
}

impl From<PairingChallenge> for Challenge {
    fn from(challenge: PairingChallenge) -> Self {
        Challenge {
            positions: challenge.positions(),
            words: challenge.words().map(str::to_owned),
        }
    }
}

/// The NoCentralDB role an agent gets in a space its accept names (NoCentralDB RFC 0019, "In the
/// SDK"; NOC-1004), as a page names it: `reader`, `writer` or `admin`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberRole {
    Reader,
    Writer,
    Admin,
}

impl MemberRole {
    /// The role by its name, `reader`, `writer` or `admin`; `None` for any other text.
    pub fn named(name: &str) -> Option<MemberRole> {
        match name {
            "reader" => Some(MemberRole::Reader),
            "writer" => Some(MemberRole::Writer),
            "admin" => Some(MemberRole::Admin),
            _ => None,
        }
    }
}

impl From<MemberRole> for Role {
    fn from(role: MemberRole) -> Role {
        match role {
            MemberRole::Reader => Role::Reader,
            MemberRole::Writer => Role::Writer,
            MemberRole::Admin => Role::Admin,
        }
    }
}

/// Why the device's call on a request failed.
#[derive(Debug)]
pub enum Refusal {
    /// The request is past its `until`.
    Lapsed,
    /// The request waits no more for this device: no such request is open, another device
    /// challenged it, this device has not challenged it yet, or it was withdrawn or answered
    /// before `until`. NoCentralDB's message says which.
    NotWaiting { message: String },
    /// The side that asked withdrew the request.
    Withdrawn,
    /// The request was declined, also by the third pair of words that did not match.
    Declined,
    /// A typed word did not match: `position` is its position, when NoCentralDB named which of
    /// the two it is, and `tries_left` how many pairs of words the request still takes.
    WrongWord {
        message: String,
        position: Option<usize>,
        tries_left: u8,
    },
    /// Any other refusal of the SDK.
    Sdk(SdkError),
}

/// The account device's side of one open request.
pub struct Answering {
    incoming: IncomingPairing,
    until_millis: i64,
    positions: Mutex<Option<[usize; 2]>>,
    wrong: AtomicU8,
}

impl Answering {
    pub fn new(incoming: IncomingPairing) -> Answering {
        Answering {
            until_millis: incoming.until().as_millis(),
            incoming,
            positions: Mutex::new(None),
            wrong: AtomicU8::new(0),
        }
    }

    /// The request as the SDK gives it.
    pub fn incoming(&self) -> &IncomingPairing {
        &self.incoming
    }

    /// Draws the two positions and sends them to the relay; the new member then shows its words
    /// at them. A request with positions already, this device's or another's, is
    /// [`Refusal::NotWaiting`].
    pub async fn challenge(&self) -> Result<[usize; 2], Refusal> {
        let positions = self
            .incoming
            .challenge()
            .await
            .map_err(|e| self.refused(e))?;
        *self.positions.lock().unwrap_or_else(|e| e.into_inner()) = Some(positions);
        Ok(positions)
    }

    /// Answers with the two words the person typed, in the order of the positions; on a match the
    /// SDK pairs the new member.
    pub async fn accept(&self, words: [&str; 2]) -> Result<(), Refusal> {
        self.accept_into(words, &[]).await.map(|_| ())
    }

    /// Accepts an agent's request, as [`Answering::accept`] does, and adds the agent to each of
    /// `spaces` with its role once the relay took the answer (NoCentralDB's `accept_agent`,
    /// NOC-1004): the spaces it was added to, in their order. With no spaces it is
    /// [`Answering::accept`]. NoCentralDB checks the spaces once the words matched and before it
    /// answers: a space where this device is no admin, one it does not hold, the account space or
    /// one named twice, and a device's request with spaces, are refused with nothing answered and
    /// the request still open.
    pub async fn accept_into(
        &self,
        words: [&str; 2],
        spaces: &[(SpaceId, Role)],
    ) -> Result<Vec<SpaceId>, Refusal> {
        let spaces: Vec<_> = spaces.iter().map(|(id, role)| (id.0, *role)).collect();
        match self.incoming.accept_agent(words, &spaces).await {
            Ok(paired) => Ok(paired
                .added
                .into_iter()
                .map(|(id, _)| SpaceId(id))
                .collect()),
            Err(e) if mismatch(&e) => Err(self.wrong_word(e)),
            Err(e) => Err(self.refused(e)),
        }
    }

    /// Declines the request, also before it was challenged.
    pub async fn decline(&self) -> Result<(), Refusal> {
        self.incoming.decline().await.map_err(|e| self.refused(e))
    }

    fn wrong_word(&self, e: SdkError) -> Refusal {
        let wrong = self.wrong.fetch_add(1, Ordering::SeqCst).saturating_add(1);
        let message = e.to_string();
        // NoCentralDB names the word only as "first" or "second" in its message (0.7.0-alpha.16).
        let which = if message.contains("second word") {
            Some(1)
        } else if message.contains("first word") {
            Some(0)
        } else {
            None
        };
        let positions = *self.positions.lock().unwrap_or_else(|e| e.into_inner());
        Refusal::WrongWord {
            message,
            position: which.and_then(|i| positions.map(|p| p[i])),
            tries_left: TRIES.saturating_sub(wrong).max(1),
        }
    }

    fn refused(&self, e: SdkError) -> Refusal {
        refused(e, Some(self.until_millis), false)
    }
}

/// The SDK's refusal of a call on a request whose `until` is `until_millis`, when known;
/// `withdrawn` when this side withdrew it.
pub fn refused(e: SdkError, until_millis: Option<i64>, withdrawn: bool) -> Refusal {
    match e.code() {
        ErrorCode::PairingDeclined => Refusal::Declined,
        ErrorCode::PairingExpired if withdrawn => Refusal::Withdrawn,
        ErrorCode::PairingExpired if until_millis.is_some_and(past) => Refusal::Lapsed,
        ErrorCode::PairingExpired | ErrorCode::NotAllowed => Refusal::NotWaiting {
            message: e.to_string(),
        },
        _ => Refusal::Sdk(e),
    }
}

/// Whether `until_millis`, since the Unix epoch, has passed by this machine's clock.
fn past(until_millis: i64) -> bool {
    i64::try_from(clock::since_epoch().as_millis()).unwrap_or(i64::MAX) >= until_millis
}

/// Whether NoCentralDB refused typed words that do not match. It refuses spaces it will not add an
/// agent to with the same `InvalidValue`, so the two are told apart by its message, which names a
/// word only for a mismatch (0.7.0-alpha.16).
fn mismatch(e: &SdkError) -> bool {
    e.code() == ErrorCode::InvalidValue && e.to_string().contains("word does not match")
}

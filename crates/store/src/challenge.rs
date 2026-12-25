//! Pairing by two typed words, as NoCentralDB 0.7 has it (its RFC 0019, "The challenge"; NXS-578):
//! the account's device challenges a request, which draws two positions of the new member's 32
//! fingerprint words; the new member shows its words at those positions, and the person types
//! them into the device that challenged. Only that device may answer, up to three pairs of words:
//! the third that does not match declines the request.
//!
//! [`Answering`] is the device's side of one request, shared by `nxs member requests`
//! (`crate::pairing_requests`) and the browser package (`crate::memory_pairing`). It keeps the
//! positions it drew, so that a wrong word names its position among the 32 words and the tries
//! left NoCentralDB gives, never a word. [`Challenge`] is the new member's side: the two positions
//! and its words at them. [`Closed`] says why a request or wait is no longer open, as NoCentralDB
//! gives it on every `PairingExpired` (its RFC 0019, "In the protocol"; NOC-1035).

use std::fmt;
use std::sync::Mutex;

use nocentraldb::{Error as SdkError, ErrorCode, IncomingPairing, PairingChallenge, Role};

use crate::id::SpaceId;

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

/// Why a pairing request or wait is no longer open, as NoCentralDB names it in the reason of every
/// `PairingExpired` (`Error::reason`, NOC-1035).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Closed {
    /// It lapsed after 10 minutes, or the device does not know how it ended.
    Lapsed,
    /// The side that asked withdrew it.
    Withdrawn,
    /// Another device of the account answered, declined or challenged it.
    Answered,
    /// The device scanned for a pairing waits for no answer from this account.
    NotWaiting,
}

impl Closed {
    /// Why `e` says a request ended: `None` unless it is `PairingExpired`.
    pub fn of(e: &SdkError) -> Option<Closed> {
        (e.code() == ErrorCode::PairingExpired).then(|| Closed::named(e.reason().unwrap_or("")))
    }

    /// The reason by NoCentralDB's name for it, `lapsed`, `withdrawn`, `answered` or
    /// `notWaiting`; any other text is `lapsed`, as NoCentralDB counts a request whose end it does
    /// not know.
    pub fn named(reason: &str) -> Closed {
        match reason {
            "withdrawn" => Closed::Withdrawn,
            "answered" => Closed::Answered,
            "notWaiting" => Closed::NotWaiting,
            _ => Closed::Lapsed,
        }
    }

    /// NoCentralDB's name for the reason.
    pub fn as_str(self) -> &'static str {
        match self {
            Closed::Lapsed => "lapsed",
            Closed::Withdrawn => "withdrawn",
            Closed::Answered => "answered",
            Closed::NotWaiting => "notWaiting",
        }
    }

    /// Why it ended, as a clause a message about the request goes on with.
    pub fn clause(self) -> &'static str {
        match self {
            Closed::Lapsed => "it lapsed after 10 minutes",
            Closed::Withdrawn => "the asking side withdrew it",
            Closed::Answered => "another device of the account already answered it",
            Closed::NotWaiting => {
                "the other device no longer waits for an answer from this account"
            }
        }
    }
}

/// What a person reads on the device: why the request ended, and what to do.
impl fmt::Display for Closed {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Closed::Lapsed => f.write_str(
                "the pairing request lapsed after 10 minutes; start pairing again on the asking side",
            ),
            Closed::Answered => write!(
                f,
                "the pairing request is no longer open: {}, so there is nothing to do on this device",
                self.clause()
            ),
            Closed::Withdrawn | Closed::NotWaiting => {
                write!(f, "the pairing request is no longer open: {}", self.clause())
            }
        }
    }
}

/// What a person reads for a typed word that does not match: its `position` among the 32 words,
/// when known, else NoCentralDB's `message`, and the `tries_left`; never a word.
pub fn wrong_word(message: &str, position: Option<usize>, tries_left: u8) -> String {
    match position {
        Some(position) => format!(
            "word {position} does not match; {tries_left} of {TRIES} tries left, and the request stays open"
        ),
        None => format!("{message} ({tries_left} of {TRIES} tries left)"),
    }
}

/// Why the device's call on a request failed.
#[derive(Debug)]
pub enum Refusal {
    /// The request lapsed after 10 minutes.
    Lapsed,
    /// The request waits no more for this device: another device challenged it, this device has
    /// not challenged it, or the scanned device waits for no answer from this account.
    /// NoCentralDB's message says which.
    NotWaiting { message: String },
    /// The side that asked withdrew the request.
    Withdrawn,
    /// Another device of the account answered, declined or challenged the request.
    Answered,
    /// The request was declined, also by the third pair of words that did not match.
    Declined,
    /// A typed word did not match: `position` is its position among the 32 words, from which of
    /// the two NoCentralDB named, and `tries_left` how many pairs of words the request still
    /// takes, as NoCentralDB counts them.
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
    positions: Mutex<Option<[usize; 2]>>,
}

impl Answering {
    pub fn new(incoming: IncomingPairing) -> Answering {
        Answering {
            incoming,
            positions: Mutex::new(None),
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
        let positions = self.incoming.challenge().await.map_err(refused)?;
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
            Err(e) if e.position().is_some() => Err(self.wrong_word(e)),
            Err(e) => Err(refused(e)),
        }
    }

    /// Declines the request, also before it was challenged.
    pub async fn decline(&self) -> Result<(), Refusal> {
        self.incoming.decline().await.map_err(refused)
    }

    fn wrong_word(&self, e: SdkError) -> Refusal {
        // NoCentralDB names the word as the first or the second typed, 1 or 2 (NOC-1039).
        let which = e.position().and_then(|p| usize::from(p).checked_sub(1));
        let positions = *self.positions.lock().unwrap_or_else(|e| e.into_inner());
        Refusal::WrongWord {
            position: which.and_then(|i| positions.and_then(|p| p.get(i).copied())),
            tries_left: e.tries_left().unwrap_or(1),
            message: e.to_string(),
        }
    }
}

/// The SDK's refusal of a call on a request: why it ended, from NoCentralDB's reason, for a
/// `PairingExpired`.
pub fn refused(e: SdkError) -> Refusal {
    match (e.code(), Closed::of(&e)) {
        (ErrorCode::PairingDeclined, _) => Refusal::Declined,
        (_, Some(Closed::Lapsed)) => Refusal::Lapsed,
        (_, Some(Closed::Withdrawn)) => Refusal::Withdrawn,
        (_, Some(Closed::Answered)) => Refusal::Answered,
        (_, Some(Closed::NotWaiting)) | (ErrorCode::NotAllowed, _) => Refusal::NotWaiting {
            message: e.to_string(),
        },
        _ => Refusal::Sdk(e),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_reason_nocentraldb_names_is_one_of_its_own_and_any_other_is_lapsed() {
        for ended in [
            Closed::Lapsed,
            Closed::Withdrawn,
            Closed::Answered,
            Closed::NotWaiting,
        ] {
            assert_eq!(Closed::named(ended.as_str()), ended);
        }
        assert_eq!(Closed::named("something new"), Closed::Lapsed);
    }

    #[test]
    fn a_wrong_word_names_its_position_and_the_tries_left_or_else_the_sdks_message() {
        assert_eq!(
            wrong_word("the second word does not match", Some(21), 1),
            "word 21 does not match; 1 of 3 tries left, and the request stays open"
        );
        assert_eq!(
            wrong_word("the second word does not match", None, 2),
            "the second word does not match (2 of 3 tries left)"
        );
    }
}

//! The browser's pairing (NXS-535; RFC 0012, "What the browser package builds", "Leg 2: the
//! pairing"): a database that becomes a device of the person's account, and a device of the
//! account that pairs another device, both through the account's pairing mailbox at the relay
//! (NoCentralDB RFC 0019, "One scan, the answer through the mailbox").
//!
//! [`open`] opens a database for pairing: it draws its member key and holds no account, so its
//! account identity is `None` until a device of the account paired it. [`wait_for_pairing`] tells
//! the relay that it waits for an answer from one account, and the returned [`Waiting`] completes
//! once a device of that account paired its invitation with [`pair_through_relay`]. The wait lives
//! in this process only; [`Waiting::withdraw`] deletes it at the relay at once, so a new wait
//! works right away, while a second wait on the same database is refused as long as one is open.
//!
//! Without a scan or a local channel for the invitation, the pairing goes by two typed words
//! instead ([`words`]), as NoCentralDB 0.7 has it: the account's device challenges the request,
//! and the person types the two words the requesting side shows.
//!
//! Every call resumes the database's sync, which the browser open leaves paused: the mailbox is
//! reached over the relay connection.

use std::fmt;

use nocentraldb::{
    AccountOrigin, Error as SdkError, ErrorCode, Invitation, OpenOptions, PairKind, PairingWait,
};

use crate::challenge::{Closed, Refusal};
use crate::memory::{CaughtUpError, Place};
use crate::model;
use crate::open::InitError;
use crate::opened::{self, Opened};
use crate::token_relay::TokenRelay;

mod fingerprint;
mod words;

pub use fingerprint::{
    fingerprint_words, fingerprint_words_match, invitation_fingerprint, InvitationFingerprint,
};

pub use words::{
    accept, add_session, follow, open_requests, request_pairing, Following, Incoming, Requested,
    SessionAdded,
};

/// Why a pairing call failed.
#[derive(Debug)]
pub enum PairingError {
    /// NoCentralDB does not allow the call on this database: a wait or request is already open,
    /// the database is already of the account, holds no account key to pair with, or syncs with
    /// no relay.
    NotAllowed { message: String },
    /// The wait or request is no longer open: `reason` says why, as NoCentralDB gave it, and is
    /// `None` where the wait ended without NoCentralDB's word, such as a wait whose answer never
    /// came.
    Expired { reason: Option<Closed> },
    /// A device of the account declined the request, also after the third pair of words that did
    /// not match.
    Declined,
    /// The request lapsed after 10 minutes (NXS-578).
    Lapsed,
    /// The side that asked withdrew the request.
    Withdrawn,
    /// Another device of the account answered, declined or challenged the request.
    Answered,
    /// The request waits no more for this device: another device challenged it, or this device
    /// has not challenged it yet.
    NotWaiting { message: String },
    /// A typed word does not match: its position, when NoCentralDB named which, and how many pairs
    /// of words the request still takes; never a word. The request stays open.
    WrongWord {
        message: String,
        position: Option<usize>,
        tries_left: u8,
    },
    /// The relay holds no pairing mailbox for the account: it does not serve the account, or no
    /// device of the account followed its mailbox yet.
    NoMailbox,
    /// A value is not what the call takes: an identity that is not 64 hex digits, a text that is
    /// no invitation, or a typed word that does not match.
    Invalid { message: String },
    /// An answer or a mailbox record does not hold for the account: it is not of the account
    /// asked, or not for this database's keys.
    Certificate { message: String },
    /// The database did not catch up on the account's spaces before it paired a device
    /// (NXS-630), within [`crate::pairing_catch_up::CATCH_UP`]: nothing was paired, and the other
    /// device still waits.
    NotCaughtUp(CaughtUpError),
    /// The space named as the repository's coordination space, which a pm session is added to
    /// with it (NXS-659), is no coordination space: nothing was answered, and the request is still
    /// open.
    NotACoordination { message: String },
    /// The database failed.
    Database { message: String },
}

impl fmt::Display for PairingError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PairingError::NotAllowed { message }
            | PairingError::Invalid { message }
            | PairingError::Certificate { message }
            | PairingError::NotWaiting { message }
            | PairingError::NotACoordination { message }
            | PairingError::Database { message } => f.write_str(message),
            PairingError::WrongWord {
                message,
                position,
                tries_left,
            } => f.write_str(&crate::challenge::wrong_word(message, *position, *tries_left)),
            PairingError::Lapsed => write!(f, "{}", Closed::Lapsed),
            PairingError::Withdrawn => write!(f, "{}", Closed::Withdrawn),
            PairingError::Answered => write!(f, "{}", Closed::Answered),
            PairingError::Expired {
                reason: Some(reason),
            } => write!(f, "the pairing is no longer open: {}", reason.clause()),
            PairingError::Expired { reason: None } => f.write_str(
                "the pairing is no longer open: it lapsed, was withdrawn, or the other device no longer waits",
            ),
            PairingError::Declined => f.write_str("a device of the account declined the pairing"),
            PairingError::NotCaughtUp(e) => f.write_str(&crate::pairing_catch_up::refusal(e)),
            PairingError::NoMailbox => f.write_str(
                "the relay holds no pairing mailbox for the account: no device of the account follows it there",
            ),
        }
    }
}

impl std::error::Error for PairingError {}

impl From<SdkError> for PairingError {
    fn from(e: SdkError) -> Self {
        let message = e.to_string();
        match e.code() {
            ErrorCode::NotAllowed => PairingError::NotAllowed { message },
            ErrorCode::PairingExpired => PairingError::Expired {
                reason: Closed::of(&e),
            },
            ErrorCode::PairingDeclined => PairingError::Declined,
            ErrorCode::UnknownMailbox => PairingError::NoMailbox,
            ErrorCode::InvalidValue => PairingError::Invalid { message },
            ErrorCode::InvalidCertificate => PairingError::Certificate { message },
            _ => PairingError::Database { message },
        }
    }
}

impl From<crate::members::MemberError> for PairingError {
    fn from(e: crate::members::MemberError) -> Self {
        use crate::members::MemberError;
        let message = e.to_string();
        match e {
            MemberError::NotAdmin { .. } | MemberError::NotAllowed { .. } => {
                PairingError::NotAllowed { message }
            }
            MemberError::NotHeld { .. }
            | MemberError::NoFreeTag
            | MemberError::Invalid { .. }
            | MemberError::NotAMemberId { .. } => PairingError::Invalid { message },
            MemberError::NotACoordination { .. } => PairingError::NotACoordination { message },
            _ => PairingError::Database { message },
        }
    }
}

impl From<Refusal> for PairingError {
    fn from(refusal: Refusal) -> Self {
        match refusal {
            Refusal::Lapsed => PairingError::Lapsed,
            Refusal::Withdrawn => PairingError::Withdrawn,
            Refusal::Answered => PairingError::Answered,
            Refusal::NotWaiting { message } => PairingError::NotWaiting { message },
            Refusal::Declined => PairingError::Declined,
            Refusal::WrongWord {
                message,
                position,
                tries_left,
            } => PairingError::WrongWord {
                message,
                position,
                tries_left,
            },
            Refusal::Sdk(e) => PairingError::from(e),
        }
    }
}

/// Opens a new database in memory for pairing, syncing through `relay` once a pairing call
/// resumes it: a fresh member key and no account.
pub async fn open(relay: TokenRelay) -> Result<Opened, InitError> {
    open_with(relay, OpenOptions::new(model::LOCK).in_memory().pairing()).await
}

/// Opens the database at `place` for pairing (NXS-579, NXS-586). Where none was opened before,
/// it makes a new one: a fresh member key and no account, until a device of the person's account
/// paired it. A pairing database opened before is reopened as it is, with the same member, still
/// waiting or with the account it was paired into, and nothing created;
/// [`crate::memory::open_persistent`] reopens it too. A database that created or recovered its
/// account is [`InitError::NotForPairing`], closed again with nothing changed: opened for
/// pairing, it would create no account space when it first pairs another device.
/// [`crate::memory_exists::exists`] tells which a place holds without opening it.
pub async fn open_persistent(place: Place<'_>, relay: TokenRelay) -> Result<Opened, InitError> {
    open_with(relay, place.options().pairing()).await
}

/// Opens the database `name` in this browser for pairing, [`open_persistent`] on OPFS with its
/// keys in IndexedDB, as [`crate::memory::open_browser`] does.
#[cfg(target_arch = "wasm32")]
pub async fn open_browser(name: &str, relay: TokenRelay) -> Result<Opened, InitError> {
    open_persistent(Place::Browser(name), relay).await
}

async fn open_with(relay: TokenRelay, options: OpenOptions) -> Result<Opened, InitError> {
    let db = nocentraldb::Db::open(relay.options(options)).await?;
    db.sync().pause().await;
    // The account's own database, reopened for pairing, would create no account space when it
    // first pairs a device (NXS-579): it is closed again before anything is written or synced.
    if matches!(
        db.account().origin(),
        Some(AccountOrigin::Created | AccountOrigin::Recovered)
    ) {
        return Err(InitError::NotForPairing);
    }
    Ok(opened::in_memory(db, relay))
}

/// This database's open wait for an answer from an account, from [`wait_for_pairing`].
pub struct Waiting {
    wait: PairingWait,
    until: String,
}

impl fmt::Debug for Waiting {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Waiting")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl Waiting {
    /// When the wait lapses, by the relay's clock, in RFC 3339: 10 minutes after the relay
    /// accepted it.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// Waits until a device of the account paired this database, and completes the pairing: the
    /// database is then a device of that account. A wait that lapsed or was withdrawn is
    /// [`PairingError::Expired`]; an answer not of the account waited for is
    /// [`PairingError::Certificate`] and changes nothing.
    pub async fn completed(&self) -> Result<(), PairingError> {
        self.wait.completed().await?;
        Ok(())
    }

    /// Withdraws the wait: the relay deletes it, [`Waiting::completed`] fails with
    /// [`PairingError::Expired`], and a new wait on the database works at once. A wait no longer
    /// open is [`PairingError::Expired`].
    pub async fn withdraw(&self) -> Result<(), PairingError> {
        Ok(self.wait.withdraw().await?)
    }
}

/// Tells the relay that `opened`'s database, opened for pairing, waits for an answer from the
/// account `identity`, 64 hex digits. An identity that is not is [`PairingError::Invalid`]; a
/// database that is already of an account, or whose wait is still open, is
/// [`PairingError::NotAllowed`], before anything reaches the relay; a relay that serves no
/// mailbox for the account is [`PairingError::NoMailbox`]. While the relay cannot be reached, it
/// waits for it.
pub async fn wait_for_pairing(opened: &Opened, identity: &str) -> Result<Waiting, PairingError> {
    opened.db().sync().resume().await;
    let wait = opened.db().account().wait_for_pairing(identity).await?;
    Ok(Waiting {
        until: wait.until().to_string(),
        wait,
    })
}

/// Pairs the device whose invitation is `invitation` into `opened`'s account and sends it the
/// answer through the relay, sealed to its keys; returns the new device's member id, 64 hex
/// digits. NoCentralDB adds it as admin wherever this device is admin; this writes no
/// `spaceMember` record. It catches up on the account's spaces first, so the new device joins
/// every one of them in the pairing (NXS-630); one that does not within
/// [`crate::pairing_catch_up::CATCH_UP`] is [`PairingError::NotCaughtUp`], and nothing is paired. A device that no longer waits for this account is
/// [`PairingError::Expired`]; a text that is no invitation is [`PairingError::Invalid`]; a
/// database that holds no account key, or syncs with no relay, is [`PairingError::NotAllowed`].
/// Once paired, it waits until the relay confirmed what the pairing wrote, up to
/// [`crate::pairing_confirmed::WITHIN`], so the new device's spaces reach it although this
/// database closes; it returns the member id however that wait ends (NXS-686).
pub async fn pair_through_relay(opened: &Opened, invitation: &str) -> Result<String, PairingError> {
    let invitation: Invitation = invitation.trim().parse()?;
    crate::pairing_catch_up::caught_up(opened, crate::pairing_catch_up::CATCH_UP)
        .await
        .map_err(PairingError::NotCaughtUp)?;
    opened
        .db()
        .account()
        .pair_through_relay(PairKind::Device, &invitation)
        .await?;
    // The pairing has happened however the wait ends; a page reads what is still unconfirmed
    // from its sync state (NXS-686).
    crate::pairing_confirmed::after_pairing(opened).await;
    Ok(invitation.member().to_string())
}

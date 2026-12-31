//! The pairing by two typed words (NXS-535, NXS-578; RFC 0012, "Without a browser on this
//! machine"; RFC 0001, "Pairing through the relay"): a database opened for pairing posts a request
//! to the account's pairing mailbox ([`request_pairing`]); a device of the account follows the
//! mailbox ([`follow`]), lists the open requests ([`open_requests`]) and challenges one, which
//! draws two positions; the requesting database then shows its two words at them
//! ([`Requested::challenged`]), and the person types them into the device that challenged, which
//! accepts with them, or declines the request.
//!
//! Accepting pairs the requesting member into the account; NoCentralDB adds a new device as admin
//! wherever the accepting device is admin. This writes no `spaceMember` record: the device that
//! joins, `nxs`, writes its own (RFC 0012, "Leg 2: the pairing").

use std::fmt;
use std::pin::Pin;

use futures_core::Stream;
use nocentraldb::{IncomingPairing, PairKind, PairingRequest};

use super::PairingError;
use crate::challenge::{self, Answering, Challenge, MemberRole};
use crate::id::SpaceId;
use crate::opened::Opened;
use crate::pairing_catch_up;
use crate::pairing_requests::SESSION_ROLE;

/// A pairing request this database posted, from [`request_pairing`]. It lives in this process
/// only.
pub struct Requested {
    request: PairingRequest,
    until: String,
}

impl fmt::Debug for Requested {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Requested")
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl Requested {
    /// When the request lapses, by the relay's clock: 10 minutes after the relay accepted it.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// Waits until a device of the account challenged the request, and gives the two positions it
    /// drew with this database's words at them, the only words the page shows. A request that
    /// closes unchallenged fails as [`Requested::completed`] does.
    pub async fn challenged(&self) -> Result<Challenge, PairingError> {
        match self.request.challenged().await {
            Ok(challenge) => Ok(challenge.into()),
            Err(e) => Err(challenge::refused(e).into()),
        }
    }

    /// Waits until a device of the account answered, and completes the pairing on acceptance: the
    /// database is then a device of that account. A declined request is
    /// [`PairingError::Declined`], one this side withdrew [`PairingError::Withdrawn`], one that
    /// lapsed after 10 minutes [`PairingError::Lapsed`], as NoCentralDB names why it ended.
    pub async fn completed(&self) -> Result<(), PairingError> {
        match self.request.completed().await {
            Ok(_) => Ok(()),
            Err(e) => Err(challenge::refused(e).into()),
        }
    }

    /// Withdraws the request: the relay deletes it, the account's devices stop showing it, and
    /// [`Requested::completed`] fails with [`PairingError::Withdrawn`].
    pub async fn withdraw(&self) -> Result<(), PairingError> {
        self.request
            .withdraw()
            .await
            .map_err(|e| challenge::refused(e).into())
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
/// first. A request another device challenged leaves the list.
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
    answering: Answering,
    member: String,
    posted_at: String,
    until: String,
}

impl fmt::Debug for Incoming {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Incoming")
            .field("kind", &self.kind())
            .field("member", &self.member)
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

impl Incoming {
    fn new(incoming: IncomingPairing) -> Incoming {
        Incoming {
            member: incoming.member_id().to_string(),
            posted_at: incoming.posted_at().to_string(),
            until: incoming.until().to_string(),
            answering: Answering::new(incoming),
        }
    }

    /// `device` for a new device of the person, `agent` for a pm session.
    pub fn kind(&self) -> &'static str {
        match self.answering.incoming().kind() {
            PairKind::Device => "device",
            PairKind::Agent => "agent",
        }
    }

    /// The requesting member's id, 64 hex digits, by which a page picks the request it was sent
    /// for.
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

    /// Challenges the request: draws two positions, counted from 1 and in order, whose words the
    /// requesting side then shows, and gives them. Only this device may then answer it. A request
    /// with positions already is [`PairingError::NotWaiting`]; one no longer open is
    /// [`PairingError::Lapsed`], [`PairingError::Withdrawn`] or [`PairingError::Answered`], as
    /// NoCentralDB names why it ended.
    pub async fn challenge(&self) -> Result<[usize; 2], PairingError> {
        Ok(self.answering.challenge().await?)
    }

    /// Accepts the request with the words the person typed from the requesting side's screen, in
    /// order, and pairs the requesting member into the account. A word that does not match is
    /// [`PairingError::WrongWord`] and leaves the request open, until the third pair declines it
    /// ([`PairingError::Declined`]); before this device's challenge, it is
    /// [`PairingError::NotWaiting`].
    pub async fn accept(&self, words: [&str; 2]) -> Result<(), PairingError> {
        Ok(self.answering.accept(words).await?)
    }

    /// Accepts an agent's request, as [`Incoming::accept`] does, and adds the agent to each of
    /// `spaces` with its role once the relay took the answer (NoCentralDB NOC-1004): the spaces
    /// it was added to, in order. With no spaces it is [`Incoming::accept`]. Each space must be
    /// one this device administers and holds, neither the account space nor named twice, and the
    /// request an agent's: otherwise it is [`PairingError::NotAllowed`] or
    /// [`PairingError::Invalid`], with nothing added or answered and the request still open.
    pub async fn accept_into(
        &self,
        words: [&str; 2],
        spaces: &[(SpaceId, MemberRole)],
    ) -> Result<Vec<SpaceId>, PairingError> {
        let spaces: Vec<_> = spaces
            .iter()
            .map(|(space, role)| (*space, (*role).into()))
            .collect();
        Ok(self.answering.accept_into(words, &spaces).await?)
    }

    /// Declines the request, also before it was challenged, which tells the requesting side.
    pub async fn decline(&self) -> Result<(), PairingError> {
        Ok(self.answering.decline().await?)
    }
}

/// Accepts `incoming`, which `opened`'s database challenged, with the words the person typed, as
/// [`Incoming::accept_into`] does with `spaces`, and gives the spaces the requesting member was
/// added to. For a device's request it catches up on the account's spaces first, so the new
/// device joins every one of them in the pairing (NXS-630); one that does not within
/// [`crate::pairing_catch_up::CATCH_UP`] is [`PairingError::NotCaughtUp`], with nothing answered
/// and the request still open. Once accepted, it waits until the relay confirmed what the accept
/// wrote, up to [`crate::pairing_confirmed::WITHIN`], and gives the spaces however that wait ends
/// (NXS-686).
pub async fn accept(
    opened: &Opened,
    incoming: &Incoming,
    words: [&str; 2],
    spaces: &[(SpaceId, MemberRole)],
) -> Result<Vec<SpaceId>, PairingError> {
    if incoming.kind() == "device" {
        pairing_catch_up::caught_up(opened, pairing_catch_up::CATCH_UP)
            .await
            .map_err(PairingError::NotCaughtUp)?;
    }
    let added = incoming.accept_into(words, spaces).await?;
    // The accept has happened however the wait ends; a page reads what is still unconfirmed from
    // its sync state (NXS-686).
    crate::pairing_confirmed::after_pairing(opened).await;
    Ok(added)
}

/// A pm session `add_session` added: its member id, and the spaces it joined, the repository space
/// first, then its ad-hoc space, then the factory space, then the coordination and its factory
/// space when it was named.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionAdded {
    pub member: String,
    pub spaces: Vec<SpaceId>,
}

/// Adds the session of `incoming`, a pm session's request this device challenged, to the
/// repository space `space` as admin and to pm's ad-hoc space as reader on the accept with `words`,
/// then writes its `pm` role record in both, with `added` and `session_name` (RFC 0012,
/// "Roles: nexus-flow's and NoCentralDB's"; NoCentralDB NOC-1004); with `coordination`, the
/// repository's coordination space as writer, with the same tag, and its factory space as reader
/// (NXS-659), which is refused unless it is a coordination space. The ad-hoc space is one this
/// device left empty, or a new one (`crate::members::session`). A wrong word is
/// [`PairingError::WrongWord`] and leaves the request open; a space this device does not hold or
/// administer is refused before the words are sent, with the request still open.
pub async fn add_session(
    opened: &Opened,
    incoming: &Incoming,
    words: [&str; 2],
    space: SpaceId,
    coordination: Option<SpaceId>,
    session_name: &str,
) -> Result<SessionAdded, PairingError> {
    if incoming.kind() != "agent" {
        return Err(PairingError::Invalid {
            message: "only an agent's request, a pm session's, is added as a session".to_owned(),
        });
    }
    let prepared =
        crate::members::session::prepare_in(opened, SESSION_ROLE, space, coordination).await?;
    let spaces = incoming
        .answering
        .accept_into(words, &prepared.spaces())
        .await?;
    let member = incoming.answering.incoming().member_id();
    prepared.record(opened, member, Some(session_name)).await?;
    // The session's records reach it only through the relay; it is added however the wait ends
    // (NXS-686).
    crate::pairing_confirmed::after_pairing(opened).await;
    Ok(SessionAdded {
        member: member.to_string(),
        spaces,
    })
}

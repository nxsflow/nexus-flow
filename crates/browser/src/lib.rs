//! nexus-flow's browser package for manufakt.io (NXS-398, slice (b)): built with `wasm-pack build
//! crates/browser --target web` and loaded in a Dedicated Worker, where the browser is the
//! device. It opens a member database in memory with a fresh identity, gives its invitation and
//! account fingerprint for `nxs member add <invitation> --role app --fingerprint <fingerprint>`,
//! syncs one space through manufakt.io's token-gated relay, and reads its tickets. It writes
//! nothing.
//!
//! This module holds what the bindings (`wasm`, on wasm32 only) answer, so it is tested
//! natively: the board [`board`] shapes from the tickets the seam lists, each ticket's [`state`],
//! the relay URL with its token ([`relay_url`]), the error a promise rejects with
//! ([`failure`]), and what `sync` reports after each turn the space is not caught up yet
//! ([`Turns`], NXS-509). Every value comes from the seam; the state reads the derived state the store
//! computed and computes none of its own.

use nexus_flow_facade::{
    Behind, CaughtUpError, Error, InitError, PairingError, SpaceId, StorageReason, Ticket,
};
use serde::Serialize;

#[cfg(target_arch = "wasm32")]
mod wasm;

/// What `tickets()` answers: the epics as projects, each with its tickets, and the tickets of no
/// listed epic. An epic is what Linear called a project (RFC 0002, "Types").
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Board {
    pub projects: Vec<Project>,
    pub unassigned: Vec<Item>,
}

/// An epic, with its child tickets in the order the seam listed them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Project {
    pub id: String,
    pub key: String,
    pub title: String,
    pub tickets: Vec<Item>,
}

/// A ticket as the board shows it: `status` and `resolution` as `nxs ticket list --json` gives
/// them, and its [`state`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Item {
    pub id: String,
    pub key: String,
    pub title: String,
    pub status: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub resolution: Option<String>,
    pub state: &'static str,
}

/// The board of `tickets`, in the order the seam listed them.
pub fn board(tickets: Vec<Ticket>) -> Board {
    let mut projects: Vec<Project> = tickets
        .iter()
        .filter(|t| t.kind == EPIC)
        .map(|t| Project {
            id: t.id.clone(),
            key: t.key.clone(),
            title: t.title.clone(),
            tickets: Vec::new(),
        })
        .collect();
    let mut unassigned = Vec::new();
    for ticket in tickets.iter().filter(|t| t.kind != EPIC) {
        let item = item(ticket);
        let epic = ticket
            .parent
            .as_deref()
            .and_then(|parent| projects.iter_mut().find(|p| p.key == parent));
        match epic {
            Some(project) => project.tickets.push(item),
            None => unassigned.push(item),
        }
    }
    Board {
        projects,
        unassigned,
    }
}

const EPIC: &str = "epic";

fn item(ticket: &Ticket) -> Item {
    Item {
        id: ticket.id.clone(),
        key: ticket.key.clone(),
        title: ticket.title.clone(),
        status: ticket.status.clone(),
        resolution: ticket.resolution.clone(),
        state: state(ticket),
    }
}

/// One word for where `ticket` stands, read from its status, its resolution and the derived
/// state the store computed (RFC 0002, "Derived state"): `in_progress`; a closed one `on_main`,
/// `done`, `canceled` or `replaced`; an open one `blocked`, `deferred`, `ready`, or `open` while
/// its readiness is not known, as for a dependency done when no checkout tells whether it is on
/// main. In the browser there is no checkout, so a done ticket is `done`, never `on_main`.
pub fn state(ticket: &Ticket) -> &'static str {
    let derived = &ticket.derived;
    match (ticket.status.as_str(), ticket.resolution.as_deref()) {
        ("in_progress", _) => "in_progress",
        ("closed", Some("canceled")) => "canceled",
        ("closed", Some("replaced")) => "replaced",
        ("closed", _) if derived.on_main == Some(true) => "on_main",
        ("closed", _) => "done",
        _ if derived.blocked == Some(true) => "blocked",
        _ if derived.deferred == Some(true) => "deferred",
        _ if derived.ready == Some(true) => "ready",
        _ => "open",
    }
}

/// A space `spaces()` lists (NXS-522): its id, and the relay the engine syncs through.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Held {
    pub space_id: String,
    /// The relay URL the page last gave `sync`, without the token `relayToken` gives; `None`
    /// while the engine has not synced. The database syncs every space through that one relay.
    pub relay_url: Option<String>,
}

/// What `spaces()` answers: each space of `held`, in that order, with the relay `relay`.
pub fn spaces(held: &[SpaceId], relay: Option<&str>) -> Vec<Held> {
    held.iter()
        .map(|space| Held {
            space_id: space.to_string(),
            relay_url: relay.map(str::to_owned),
        })
        .collect()
}

/// `url` with the relay token `token` in its query string as `access_token`, as manufakt.io's
/// relay takes it (RFC 0011, "Agent sessions on manufakt.io's relay").
pub fn relay_url(url: &str, token: &str) -> String {
    let separator = if url.contains('?') { '&' } else { '?' };
    format!("{url}{separator}access_token={}", encode(token))
}

/// `text` percent-encoded but for the unreserved characters of RFC 3986.
fn encode(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                out.push(byte as char)
            }
            _ => out.push_str(&format!("%{byte:02X}")),
        }
    }
    out
}

/// What a promise rejects with: `{ kind, message }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Failure {
    /// `pairing-refused` when the member is not, or no longer, a member of the space;
    /// `relay` when the relay cannot be used, its token could not be had, or a sync timed out;
    /// for `openPersistent` (NXS-522), `storage-unavailable` when the browser offers no OPFS, as
    /// a private window of Firefox or Safari, `storage-failed` when the database's storage failed,
    /// most often because another tab holds it, and `storage-lost` when the browser dropped its
    /// files while it kept its keys, so the device must be paired again under a new name;
    /// for the pairing calls (NXS-535), `not-allowed` when the database does not allow the call,
    /// as a second wait or request while one is open, `pairing-expired` when the wait or request
    /// lapsed or was withdrawn, or the other device no longer waits, `pairing-declined` when a
    /// device of the account declined the request, `no-mailbox` when the relay holds no pairing
    /// mailbox for the account, `invalid` for an identity, invitation or word that is not one,
    /// and `invalid-certificate` for an answer or mailbox record that does not hold for the
    /// account; `other` for anything else.
    pub kind: &'static str,
    /// What went wrong, for a person; never a key.
    pub message: String,
}

/// The failure of `error`.
pub fn failure(error: &Error) -> Failure {
    let kind = match error {
        Error::CaughtUp(CaughtUpError::Removed { .. }) => "pairing-refused",
        Error::CaughtUp(CaughtUpError::Relay { .. } | CaughtUpError::TimedOut(_))
        | Error::Sync(_) => "relay",
        Error::Open(InitError::Storage { reason, .. }) => match reason {
            StorageReason::Unavailable => "storage-unavailable",
            StorageReason::Failed => "storage-failed",
            StorageReason::Lost => "storage-lost",
        },
        Error::RelayPairing(pairing) => match pairing {
            PairingError::NotAllowed { .. } => "not-allowed",
            PairingError::Expired => "pairing-expired",
            PairingError::Declined => "pairing-declined",
            PairingError::NoMailbox => "no-mailbox",
            PairingError::Invalid { .. } => "invalid",
            PairingError::Certificate { .. } => "invalid-certificate",
            PairingError::Database { .. } => "other",
        },
        _ => "other",
    };
    Failure {
        kind,
        message: error.to_string(),
    }
}

/// A failure of the package itself, such as a call after `close()`.
pub fn other(message: &str) -> Failure {
    Failure {
        kind: "other",
        message: message.to_owned(),
    }
}

/// What `sync`'s `onStatus` callback gets after each turn the space is not caught up yet: what
/// the seam's wait reported as still behind, so the page can show why the sync waits.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Status {
    /// The space the sync waits for; `null` when the report names none.
    pub space_id: Option<String>,
    /// The relay connection: `connected`, `connecting`, `offline`, `paused` or `none`.
    pub connection: &'static str,
    /// The SDK's sync error at the end of this turn, by its code; never content. The SDK clears
    /// it on each new connection, and some of its connections end without any code, such as one
    /// whose download of a large entry failed: the connection then cycles with `error` null.
    pub error: Option<String>,
    /// Whether the database holds any of the space yet: it does once the membership arrived.
    pub held: bool,
    /// Whether a pull reached the relay's head since the database opened.
    pub initial_sync_complete: bool,
    /// How many relay positions of the space the member heard of but has not folded.
    pub behind: u64,
    /// This member's changes the relay has not confirmed.
    pub unconfirmed: u64,
    /// The last error any turn of this sync reported, kept while later turns report none.
    pub last_error: Option<String>,
    /// In how many turns of this sync `last_error` was reported since another error replaced it.
    pub error_turns: u32,
}

/// The turns of one sync: makes each turn's [`Status`], counting an error that comes back.
#[derive(Debug, Default)]
pub struct Turns {
    last_error: Option<String>,
    error_turns: u32,
}

impl Turns {
    /// The status of a turn that ended with `behind` still to wait for.
    pub fn turn(&mut self, behind: &Behind) -> Status {
        if let Some(error) = &behind.error {
            if self.last_error.as_ref() == Some(error) {
                self.error_turns += 1;
            } else {
                self.last_error = Some(error.clone());
                self.error_turns = 1;
            }
        }
        let space = behind.spaces.first();
        Status {
            space_id: space.map(|s| s.space.to_string()),
            connection: behind.connection,
            error: behind.error.clone(),
            held: space.is_some_and(|s| s.held),
            initial_sync_complete: space.is_some_and(|s| s.initial_sync_complete),
            behind: space.map_or(0, |s| s.behind),
            unconfirmed: behind.unconfirmed,
            last_error: self.last_error.clone(),
            error_turns: self.error_turns,
        }
    }
}

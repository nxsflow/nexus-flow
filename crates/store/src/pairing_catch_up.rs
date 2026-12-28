//! The catch-up a device of the account makes before it pairs another device (NXS-630). The SDK
//! adds the new device to the spaces the pairing device holds when it pairs; a space the pairing
//! device has not synced yet, such as one made while it was closed, reaches the new device only
//! once the pairing device folded it, through the SDK's follow-add, and not at all once it closed.
//! So both ways a device pairs another, through the relay with the scanned invitation
//! ([`crate::memory_pairing::pair_through_relay`]) and by accepting a request by two typed words
//! ([`crate::pairing_requests::PairingRequests::accept`], and the browser's accept), first wait
//! until the device holds every space the relay named to it, each caught up, so the pairing adds
//! the new device to all of them in one commit.
//!
//! NoCentralDB gives an app no list of the account's spaces (NXS-627): the wait takes the spaces
//! the relay's `welcome` names on the device's connection, those its memberships hold, as
//! [`crate::memory_spaces::all_caught_up`] does. Unlike that wait it opens no space in `opened`,
//! so the reads of a pairing device stay as they were.

use std::time::Duration;

use nocentraldb::{Connection, SpaceModel};

use crate::clock::{self, Instant};
use crate::id::SpaceId;
use crate::memory::{relay_failed, CaughtUpError};
use crate::open::InitError;
use crate::opened::Opened;
use crate::sync::{connection, syncing, Behind, SpaceBehind, POLL};
use crate::unheld::{self, Unheld};

/// How long a device of the account waits for its catch-up before it refuses to pair: long enough
/// for a device that was closed a while to fold the spaces made meanwhile, and well within the 10
/// minutes a pairing request stays open, so the person can try again.
pub const CATCH_UP: Duration = Duration::from_secs(60);

/// Why a device refused to pair another, for a person, from the catch-up's `error`: the pairing
/// is left open, so the person can try again once the device synced.
pub(crate) fn refusal(error: &CaughtUpError) -> String {
    format!(
        "this device has not caught up on the account's spaces, so it paired no device: the new device would miss the spaces not synced here yet; try again once this device synced ({error})"
    )
}

/// Syncs `opened` until it holds every space the relay named to it, each caught up: once it is
/// connected, so the relay's `welcome` named every space of its member, no space is still being
/// joined and none of nexus-flow's model it is a member of is behind. A space still being joined
/// is waited for without being opened, since it may be the account space, of another model
/// (NXS-621). A connection that goes on without a space it is joining is connected again
/// (NXS-598, [`crate::unheld`]), and so is one that goes on with a space behind: a change too
/// large to come inline, such as a factory text the device itself pushed (NXS-636), comes as a
/// download link, and the SDK pulls it only in its next round, which an idle connection starts
/// only after minutes; a new connection pulls every space at once. That reconnect is a stop-gap
/// for NoCentralDB's NOC-1057 and goes once the SDK pulls such a change in the same round. A wait that outlasts `timeout` fails with
/// [`CaughtUpError::TimedOut`] and the spaces still behind; a relay that cannot be used with
/// [`CaughtUpError::Relay`].
pub async fn caught_up(opened: &Opened, timeout: Duration) -> Result<(), CaughtUpError> {
    opened.db().sync().resume().await;
    let deadline = Instant::now() + timeout;
    let mut unheld = Unheld::default();
    loop {
        let sync = opened.db().sync().current();
        relay_failed(opened, &sync)?;
        let behind = behind(opened).await?;
        let connected = sync.connection == Connection::Connected;
        if connected && behind.is_empty() {
            return Ok(());
        }
        let waiting =
            connected && syncing(&sync.error) && behind.iter().any(|s| !s.held || s.behind > 0);
        if unheld.reconnect(waiting) {
            unheld::reconnect(opened).await;
            continue;
        }
        if Instant::now() >= deadline {
            return Err(CaughtUpError::TimedOut(Behind {
                connection: connection(sync.connection),
                error: sync.error,
                unconfirmed: sync.unconfirmed,
                spaces: behind,
            }));
        }
        clock::sleep(POLL).await;
    }
}

/// The spaces of `opened`'s database that are not caught up: those it is still joining, and those
/// of nexus-flow's model it is a member of whose first sync is not complete or that are behind.
async fn behind(opened: &Opened) -> Result<Vec<SpaceBehind>, InitError> {
    let mut behind = Vec::new();
    for info in opened.db().spaces().list().await? {
        let space = SpaceId(info.id);
        if info.joining {
            behind.push(SpaceBehind {
                space,
                held: false,
                initial_sync_complete: false,
                behind: 0,
            });
            continue;
        }
        if info.model != Some(SpaceModel::Ours) || info.role.is_none() {
            continue;
        }
        let status = opened.db().spaces().get(info.id).await?.status().current();
        if !status.initial_sync_complete || status.behind > 0 {
            behind.push(SpaceBehind {
                space,
                held: true,
                initial_sync_complete: status.initial_sync_complete,
                behind: status.behind,
            });
        }
    }
    Ok(behind)
}

//! After a pairing, until the relay confirmed what it wrote (NXS-686). A device of the account that
//! pairs another, through the relay with the scanned invitation or by accepting a request by two
//! typed words, writes the new device's memberships of the account's spaces, and a session's
//! records, into its own database. They reach the new device only once the relay took them, so a
//! device that closes right after the pairing leaves the new device in the account but in none of
//! its spaces until it syncs again; a page whose database lives in memory loses them. So each
//! pairing waits, bounded by [`WITHIN`], until the relay confirmed this database's changes. The
//! pairing has happened either way: a wait that ends first is no error, and the
//! [`Confirmation`] it gives says what is still unconfirmed, or what the relay refused.

use std::time::Duration;

use crate::clock::{self, Instant};
use crate::opened::Opened;
use crate::sync::{refused, SpaceRefused, POLL};

/// How long a pairing waits for the relay to confirm what it wrote: long enough for a relay that
/// answers at all, short enough that a person is not kept waiting by one that does not.
pub const WITHIN: Duration = Duration::from_secs(30);

#[cfg(feature = "test-support")]
static TEST_WITHIN: std::sync::Mutex<Option<Duration>> = std::sync::Mutex::new(None);

/// Sets how long a pairing waits in this process instead of [`WITHIN`], for a test of the limit;
/// `None` restores it.
#[cfg(feature = "test-support")]
pub fn set_within_for_tests(within: Option<Duration>) {
    *TEST_WITHIN.lock().unwrap_or_else(|e| e.into_inner()) = within;
}

fn within() -> Duration {
    #[cfg(feature = "test-support")]
    if let Some(within) = *TEST_WITHIN.lock().unwrap_or_else(|e| e.into_inner()) {
        return within;
    }
    WITHIN
}

/// What of a pairing's changes the relay had not confirmed when the wait ended.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Confirmation {
    /// This database's changes the relay had neither confirmed nor refused: they go out with its
    /// next sync.
    pub unconfirmed: u64,
    /// The spaces whose changes the relay refused, as `nxs sync` reports them: those never leave
    /// this device.
    pub refused: Vec<SpaceRefused>,
}

impl Confirmation {
    /// Whether the relay confirmed everything.
    pub fn confirmed(&self) -> bool {
        self.unconfirmed == 0 && self.refused.is_empty()
    }
}

/// Waits until the relay confirmed every change of `opened`'s database, or refused some, or the
/// limit passed, and says which.
pub(crate) async fn after_pairing(opened: &Opened) -> Confirmation {
    confirmed(opened, within()).await
}

/// Waits up to `within` until the relay confirmed every change of `opened`'s database; it ends
/// early once the relay refused changes, since waiting changes nothing for those, and at once for
/// a database that syncs with no relay, in island mode, where nothing confirms them.
pub async fn confirmed(opened: &Opened, within: Duration) -> Confirmation {
    let within = match opened.relay().is_none() && opened.token().is_none() {
        true => Duration::ZERO,
        false => within,
    };
    let deadline = Instant::now() + within;
    loop {
        let unconfirmed = opened.db().sync().current().unconfirmed;
        let refused = refused(opened);
        if unconfirmed == 0 || !refused.is_empty() || Instant::now() >= deadline {
            return Confirmation {
                unconfirmed,
                refused,
            };
        }
        clock::sleep(POLL).await;
    }
}

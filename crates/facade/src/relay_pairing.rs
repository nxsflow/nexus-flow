//! The browser's pairing on the seam (NXS-535; RFC 0012, "What the browser package builds"): an
//! engine on a database opened for pairing, which waits until a device of the person's account
//! paired it through the relay, and an engine on a device of the account, which pairs a waiting
//! device. The browser package reaches the SDK's pairing only through these.

use nexus_flow_store::memory_pairing::{self, Waiting};
use nexus_flow_store::token_relay::{RelayError, TokenRelay};

use crate::engine::{Engine, Error};

impl Engine {
    /// Opens a database in memory for pairing: a fresh member key and no account, so
    /// [`Engine::account_identity`] is `None` until a device of the account paired it. It syncs
    /// through the token-gated relay `url` gives, as [`Engine::open_in_memory`]'s does, once a
    /// pairing call first reaches the relay.
    pub async fn open_for_pairing_in_memory<U, UF>(url: U) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        let relay = TokenRelay::new(url, |_identity| async { Err(RelayError::Unavailable) });
        let opened = memory_pairing::open(relay).await?;
        Ok(Engine { opened, data: None })
    }

    /// Opens the database `name` in this browser for pairing, on OPFS with its keys in
    /// IndexedDB, as [`Engine::open_browser`] does: a name not opened before is a new database
    /// with a fresh member key and no account; one opened before keeps the account it was paired
    /// into. One tab of the origin at a time.
    #[cfg(target_arch = "wasm32")]
    pub async fn open_browser_for_pairing<U, UF>(name: &str, url: U) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        let relay = TokenRelay::new(url, |_identity| async { Err(RelayError::Unavailable) });
        let opened = memory_pairing::open_browser(name, relay).await?;
        Ok(Engine { opened, data: None })
    }

    /// Tells the relay that this engine's database, opened for pairing, waits for an answer from
    /// the account `identity`, 64 hex digits, and returns the wait: [`Waiting::completed`]
    /// resolves once a device of the account paired it, [`Waiting::withdraw`] ends it at once.
    /// The wait lives in this process only, and a second one on the same database is refused
    /// while the first is open.
    pub async fn wait_for_pairing(&self, identity: &str) -> Result<Waiting, Error> {
        Ok(memory_pairing::wait_for_pairing(&self.opened, identity).await?)
    }

    /// Pairs the waiting device whose invitation is `invitation` into this engine's account and
    /// sends it the answer through the relay; returns the new device's member id. NoCentralDB
    /// adds it as admin wherever this device is admin; this writes no `spaceMember` record.
    pub async fn pair_through_relay(&self, invitation: &str) -> Result<String, Error> {
        Ok(memory_pairing::pair_through_relay(&self.opened, invitation).await?)
    }
}

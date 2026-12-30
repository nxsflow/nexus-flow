//! The browser's pairing on the seam (NXS-535; RFC 0012, "What the browser package builds"): an
//! engine on a database opened for pairing, which waits until a device of the person's account
//! paired it through the relay, and an engine on a device of the account, which pairs a waiting
//! device. The browser package reaches the SDK's pairing only through these.

use nexus_flow_store::challenge::MemberRole;
use nexus_flow_store::id::SpaceId;
use nexus_flow_store::memory_pairing::{
    self, Following, Incoming, Requested, SessionAdded, Waiting,
};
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

    /// Opens a new database `name` in this browser for pairing, on OPFS with its keys in
    /// IndexedDB, as [`Engine::open_browser`] does: a fresh member key and no account.
    /// [`Engine::open_browser`] reopens it later, paired or still waiting (NXS-579). A database
    /// that created or recovered its account is [`InitError::NotForPairing`](crate::InitError),
    /// closed again with nothing changed, since opened for pairing it would create no account
    /// space when it first pairs another device. One tab of the origin at a time.
    #[cfg(target_arch = "wasm32")]
    pub async fn open_browser_for_pairing<U, UF>(name: &str, url: U) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        Engine::open_browser_for_pairing_with(name, url, crate::engine::no_admission).await
    }

    /// Opens a new database `name` in this browser for pairing as
    /// [`Engine::open_browser_for_pairing`] does, with `admission` as the function the SDK
    /// fetches an admission with once the database is paired into the account, as
    /// [`Engine::open_in_memory_with`] takes it (NXS-607).
    #[cfg(target_arch = "wasm32")]
    pub async fn open_browser_for_pairing_with<U, UF, A, AF>(
        name: &str,
        url: U,
        admission: A,
    ) -> Result<Self, Error>
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: std::future::Future<Output = Result<String, RelayError>> + 'static,
        A: Fn(String) -> AF + Send + Sync + 'static,
        AF: std::future::Future<Output = Result<String, RelayError>> + 'static,
    {
        let relay = TokenRelay::new(url, admission);
        let opened = memory_pairing::open_browser(name, relay).await?;
        Ok(Engine { opened, data: None })
    }

    /// What this browser holds under the name `name` (NXS-586), before a page chooses its opener:
    /// `None` where no database was opened under it, else its [`DatabaseKind`](crate::DatabaseKind),
    /// an account database [`Engine::open_browser`] reopens and
    /// [`Engine::open_browser_for_pairing`] refuses, or a pairing database, paired or waiting,
    /// that either reopens, also while an engine of this process holds it open, which keeps
    /// working. It creates nothing and changes nothing: under a name not opened
    /// before it opens no database and draws no keys. A browser without OPFS and storage another
    /// tab holds are each [`InitError::Storage`](crate::InitError), as at an open.
    #[cfg(target_arch = "wasm32")]
    pub async fn browser_database(name: &str) -> Result<Option<crate::DatabaseKind>, Error> {
        Ok(nexus_flow_store::memory_exists::exists_browser(name).await?)
    }

    /// Deletes the closed database `name` in this browser with its keys (NXS-607), as
    /// `discardPairing` does once it closed a database that waits to be paired. A database an
    /// engine of this process still holds open, or one with changes no relay confirmed, is refused
    /// and nothing is deleted.
    #[cfg(target_arch = "wasm32")]
    pub async fn delete_browser_database(name: &str) -> Result<(), Error> {
        Ok(nexus_flow_store::memory_exists::delete_browser(name).await?)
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

    /// Asks the account `identity`, 64 hex digits, to pair this engine's database, opened for
    /// pairing, through the account's pairing mailbox at the relay, for the way without a scan or
    /// a local channel: [`Requested::challenged`] gives the two words the page shows once a device
    /// of the account challenged the request, which the person types into that device, and
    /// [`Requested::completed`] resolves once it accepted. The request lives in this process only.
    pub async fn request_account_pairing(&self, identity: &str) -> Result<Requested, Error> {
        Ok(memory_pairing::request_pairing(&self.opened, identity).await?)
    }

    /// Follows the account's pairing mailbox from this engine's database, a device of the
    /// account, while the returned handle is held; [`Engine::account_requests`] lists what
    /// arrives. A database that holds no account key is refused.
    pub async fn follow_account_requests(&self) -> Result<Following, Error> {
        Ok(memory_pairing::follow(&self.opened).await?)
    }

    /// Adds the pm session of `request`, which this engine challenged, to the repository space
    /// `space` as admin and to pm's ad-hoc space as reader, on the accept with `words`, and writes
    /// its `pm` role record in both with `added` and `session_name` (RFC 0012, `addSession`;
    /// NoCentralDB NOC-1004). A wrong word leaves the request open.
    pub async fn add_session(
        &self,
        request: &Incoming,
        words: [&str; 2],
        space: SpaceId,
        session_name: &str,
    ) -> Result<SessionAdded, Error> {
        self.add_session_with(request, words, space, None, session_name)
            .await
    }

    /// [`Engine::add_session`], and with `coordination`, the repository's coordination space,
    /// adds the session there too in the same accept, as writer with the `pm` role record and the
    /// same tag, and to the coordination's factory space as reader, as `nxs member add --role pm`
    /// does (NXS-659). A space that is no coordination space is
    /// [`PairingError::NotACoordination`](crate::PairingError), with nothing answered.
    pub async fn add_session_with(
        &self,
        request: &Incoming,
        words: [&str; 2],
        space: SpaceId,
        coordination: Option<SpaceId>,
        session_name: &str,
    ) -> Result<SessionAdded, Error> {
        Ok(memory_pairing::add_session(
            &self.opened,
            request,
            words,
            space,
            coordination,
            session_name,
        )
        .await?)
    }

    /// Accepts `request`, which this engine challenged, with the words the person typed, and for
    /// an agent's request adds it to each of `spaces` with its role; gives the spaces it was added
    /// to. A wrong word leaves the request open.
    pub async fn accept_account_request(
        &self,
        request: &Incoming,
        words: [&str; 2],
        spaces: &[(SpaceId, MemberRole)],
    ) -> Result<Vec<SpaceId>, Error> {
        Ok(memory_pairing::accept(&self.opened, request, words, spaces).await?)
    }

    /// The open pairing requests this engine's database last received while it follows the
    /// mailbox, oldest first; [`Incoming::challenge`] draws the positions whose words accept one.
    pub fn account_requests(&self) -> Result<Vec<Incoming>, Error> {
        Ok(memory_pairing::open_requests(&self.opened)?)
    }

    /// The fingerprint of this engine's account as its 32 words, in order, which the person
    /// compares on a device they already use after a pairing (NXS-540); `None` for a database
    /// that holds no account, such as one waiting to be paired.
    pub fn account_fingerprint_words(&self) -> Option<Vec<String>> {
        memory_pairing::fingerprint_words(&self.opened)
    }

    /// Whether every word is this engine's account fingerprint word at its position, counted
    /// from 1, ignoring case and the spaces around it: the check on the device the person already
    /// uses, with the positions the new device drew at random for this check. A database without
    /// an account matches no words. Fewer than three words, a position given twice, or one outside
    /// 1 to 32 is [`crate::PairingError::Invalid`]; a failure never says which word did not match.
    pub fn account_fingerprint_words_match(&self, words: &[(usize, &str)]) -> Result<bool, Error> {
        Ok(memory_pairing::fingerprint_words_match(
            &self.opened,
            words,
        )?)
    }
}

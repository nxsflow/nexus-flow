//! The other end of a pairing request without a scan, for the tests of `nxs member requests`
//! (RFC 0001, "Pairing through the relay"; RFC 0011, "The person accepts"): a new device or a pm
//! session that posts its request to an account's pairing mailbox at a relay
//! (`Account::request_pairing`), shows its two words once a device of the account challenged it,
//! and learns what became of it.
//! nexus-flow builds this side in `nxs device join --words` and `nxs session request-pairing`;
//! until then the tests post the request here.

use std::path::Path;
use std::time::{Duration, Instant};

use nocentraldb::{Db, ErrorCode, IncomingPairing, OpenOptions, PairingRequest, PairingWait};

use crate::challenge::Challenge;
use crate::model;

/// How long a request keeps being posted while the relay holds no mailbox for the account yet:
/// the record reaches the relay once a device of the account follows its requests.
const POSTING: Duration = Duration::from_secs(30);

/// A database waiting to be paired, with its open request to an account.
pub struct Asking {
    // The request lives in this process only, beside the database it was posted from.
    request: PairingRequest,
    _db: Db,
}

impl Asking {
    /// A new device in `folder` asks the account `identity` at the relay `url`.
    pub async fn device(folder: &Path, url: &str, identity: &str) -> Asking {
        Asking::post(options(folder, url), identity).await
    }

    /// A pm session's database in `folder`, opened as an agent for pairing, asks the account
    /// `identity` at the relay `url`.
    pub async fn agent(folder: &Path, url: &str, identity: &str) -> Asking {
        Asking::post(options(folder, url).agent(), identity).await
    }

    async fn post(options: OpenOptions, identity: &str) -> Asking {
        let db = Db::open(options).await.expect("the asking database");
        let until = Instant::now() + POSTING;
        loop {
            match db.account().request_pairing(identity).await {
                Ok(request) => return Asking { request, _db: db },
                Err(e) if e.code() == ErrorCode::UnknownMailbox && Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => panic!("the request is not posted: {e}"),
            }
        }
    }

    /// The asking member's id, as the accepting device lists the request.
    pub fn member(&self) -> String {
        self._db.member().to_string()
    }

    /// The two positions a device of the account drew and this side's words at them, as the
    /// person reads them from this side's screen, once the request was challenged. It waits on a
    /// runtime of its own, since the SDK's wait reads Tokio's timers.
    pub fn challenged(&self) -> Challenge {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a runtime for the wait");
        runtime
            .block_on(self.request.challenged())
            .expect("the request was challenged")
            .into()
    }

    /// Withdraws the request at the relay, as the asking side does when the person stops it, and
    /// returns once the relay took the withdrawal. It runs on a runtime of its own, since the SDK's
    /// call reads Tokio's timers.
    pub fn withdraw(&self) {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime for the withdrawal");
        runtime
            .block_on(self.request.withdraw())
            .expect("the request is withdrawn");
    }

    /// What became of the request once a device of the account answered it: `Ok` when it was
    /// accepted and the pairing completed, otherwise the SDK's error code, such as
    /// `PairingDeclined`. It waits on a runtime of its own, since the SDK's wait reads Tokio's
    /// timers.
    pub fn outcome(&self) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a runtime for the wait");
        runtime
            .block_on(self.request.completed())
            .map(|_| ())
            .map_err(|e| format!("{:?}", e.code()))
    }
}

/// A new database waiting for an answer from an account through the relay, as a browser's
/// pairing database does once `nxs` is to pair it (RFC 0012, "Leg 2: the pairing", `join=browser`;
/// NoCentralDB RFC 0019, "One scan, the answer through the mailbox"). It posts nothing to the
/// mailbox, so the account's devices see no request.
pub struct Waiting {
    invitation: String,
    wait: PairingWait,
    _db: Db,
}

impl Waiting {
    /// A new device in `folder` waits for an answer from the account `identity` at the relay `url`.
    pub async fn device(folder: &Path, url: &str, identity: &str) -> Waiting {
        let db = Db::open(options(folder, url))
            .await
            .expect("the waiting database");
        let invitation = db.invitation().await.to_string();
        let until = Instant::now() + POSTING;
        loop {
            match db.account().wait_for_pairing(identity).await {
                Ok(wait) => {
                    return Waiting {
                        invitation,
                        wait,
                        _db: db,
                    }
                }
                Err(e) if e.code() == ErrorCode::UnknownMailbox && Instant::now() < until => {
                    std::thread::sleep(Duration::from_millis(50));
                }
                Err(e) => panic!("the wait is not posted: {e}"),
            }
        }
    }

    /// Whether the database lists `space` as open, not joining, within `timeout`: once paired, it
    /// syncs the spaces the pairing added it to.
    pub fn lists_within(&self, space: crate::id::SpaceId, timeout: Duration) -> bool {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime for the wait");
        runtime.block_on(async {
            self._db.sync().resume().await;
            let until = Instant::now() + timeout;
            loop {
                let spaces = self._db.spaces().list().await.unwrap_or_default();
                if spaces.iter().any(|s| s.id == space.0 && !s.joining) {
                    return true;
                }
                if Instant::now() >= until {
                    return false;
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            }
        })
    }

    /// The waiting database's invitation, which the device of the account pairs.
    pub fn invitation(&self) -> &str {
        &self.invitation
    }

    /// What became of the wait: `Ok` once a device of the account paired it and the pairing
    /// completed, otherwise the SDK's error code, such as `PairingExpired`. It waits on a runtime
    /// of its own, since the SDK's wait reads Tokio's timers.
    pub fn outcome(&self) -> Result<(), String> {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_time()
            .build()
            .expect("a runtime for the wait");
        runtime
            .block_on(self.wait.completed())
            .map(|_| ())
            .map_err(|e| format!("{:?}", e.code()))
    }

    /// The account the waiting database belongs to once paired: its identity.
    pub fn account(&self) -> Option<String> {
        self._db.account().identity()
    }
}

/// A database of an account, such as a browser that was paired into it, that pairs a waiting
/// device through the relay, as the connect page does with `join=nxs` (RFC 0012, "Leg 2").
pub struct AccountDevice {
    db: Db,
}

impl AccountDevice {
    /// Opens the database in `folder` again, syncing through the relay `url`.
    pub async fn open(folder: &Path, url: &str) -> AccountDevice {
        let options = OpenOptions::new(model::LOCK)
            .path(folder.join("db"))
            .key_file(folder.join("member.keys"))
            .relay(url);
        AccountDevice {
            db: Db::open(options).await.expect("the account's database"),
        }
    }

    /// The identity of the account this database holds.
    pub fn identity(&self) -> Option<String> {
        self.db.account().identity()
    }

    /// Pairs the waiting device of `invitation` through the relay: `Ok`, or the SDK's error code.
    /// It catches up first, since the SDK adds the new device to the spaces this database holds
    /// when it pairs: a space it has not synced yet would reach the new device only once this
    /// database folded it, and not at all once it closed (NXS-627). Returns once the relay
    /// confirmed the changes the pairing wrote here, such as the spaces it added the new device
    /// to, so they reach the new device although this database closes.
    pub fn pair(&self, invitation: &str) -> Result<(), String> {
        let invitation: nocentraldb::Invitation = invitation
            .parse()
            .map_err(|e: nocentraldb::Error| e.to_string())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime for the pairing");
        runtime.block_on(self.caught_up())?;
        runtime
            .block_on(
                self.db
                    .account()
                    .pair_through_relay(nocentraldb::PairKind::Device, &invitation),
            )
            .map_err(|e| format!("{:?}", e.code()))?;
        let until = std::time::Instant::now() + std::time::Duration::from_secs(30);
        while self.db.sync().current().unconfirmed > 0 && std::time::Instant::now() < until {
            std::thread::sleep(std::time::Duration::from_millis(20));
        }
        Ok(())
    }
}

impl AccountDevice {
    /// Syncs until this database holds every space the relay named to it, each caught up: once it
    /// is connected, so the relay named every space it is a member of in `welcome`, no space is
    /// still being joined and none of its own model is behind. `Err` when that takes longer than
    /// [`POSTING`].
    async fn caught_up(&self) -> Result<(), String> {
        self.db.sync().resume().await;
        let until = Instant::now() + POSTING;
        loop {
            let connected =
                self.db.sync().current().connection == nocentraldb::Connection::Connected;
            let spaces = self
                .db
                .spaces()
                .list()
                .await
                .map_err(|e| format!("{:?}", e.code()))?;
            let mut behind = false;
            for info in &spaces {
                if info.joining {
                    behind = true;
                    break;
                }
                if info.model != Some(nocentraldb::SpaceModel::Ours) || info.role.is_none() {
                    continue;
                }
                let status = match self.db.spaces().get(info.id).await {
                    Ok(space) => space.status().current(),
                    Err(_) => {
                        behind = true;
                        break;
                    }
                };
                if !status.initial_sync_complete || status.behind > 0 {
                    behind = true;
                    break;
                }
            }
            if connected && !behind {
                return Ok(());
            }
            if Instant::now() >= until {
                return Err("the browser did not catch up before it paired".to_owned());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }
}

impl AccountDevice {
    /// Challenges the first request in the account's pairing mailbox, as `nxs member requests`
    /// does: the asking side then shows its words at the positions drawn. `Err` with the SDK's
    /// error code, or when no request arrived within [`POSTING`].
    pub fn challenge(&self) -> Result<Challenged<'_>, String> {
        let runtime = runtime();
        let (incoming, following) = runtime.block_on(self.first())?;
        let positions = runtime
            .block_on(incoming.challenge())
            .map_err(|e| format!("{:?}", e.code()))?;
        Ok(Challenged {
            device: self,
            incoming,
            positions,
            runtime,
            _following: following,
        })
    }

    /// Declines the first request in the account's pairing mailbox: `Ok`, or the SDK's error code.
    pub fn decline(&self) -> Result<(), String> {
        let runtime = runtime();
        let (incoming, _following) = runtime.block_on(self.first())?;
        runtime
            .block_on(incoming.decline())
            .map_err(|e| format!("{:?}", e.code()))
    }

    /// Follows the account's mailbox until a request arrives, within [`POSTING`]; the device
    /// follows it while the stream it gives is held.
    async fn first(&self) -> Result<(IncomingPairing, Following), String> {
        let account = self.db.account();
        let requests = account
            .pairing_requests()
            .map_err(|e| format!("{:?}", e.code()))?;
        let following: Following = Box::pin(requests.subscribe());
        self.db.sync().resume().await;
        let until = Instant::now() + POSTING;
        loop {
            if let Some(incoming) = requests.current().into_iter().next() {
                return Ok((incoming, following));
            }
            if Instant::now() >= until {
                return Err("no request arrived".to_owned());
            }
            tokio::time::sleep(Duration::from_millis(50)).await;
        }
    }

    /// Waits until the relay confirmed the changes this database wrote, within [`POSTING`].
    fn confirmed(&self) {
        let until = Instant::now() + POSTING;
        while self.db.sync().current().unconfirmed > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

/// A request an [`AccountDevice`] challenged: only it may answer.
pub struct Challenged<'a> {
    device: &'a AccountDevice,
    incoming: IncomingPairing,
    positions: [usize; 2],
    /// The runtime the challenge ran on, which keeps the relay connection's tasks for the answer.
    runtime: tokio::runtime::Runtime,
    _following: Following,
}

/// The device's follow of the account's mailbox.
type Following = std::pin::Pin<Box<dyn futures_core::Stream<Item = Vec<IncomingPairing>> + Unpin>>;

impl Challenged<'_> {
    /// The two positions drawn, counted from 1 and in order.
    pub fn positions(&self) -> [usize; 2] {
        self.positions
    }

    /// Accepts with the words the person typed from the asking side's screen, as `nxs member
    /// requests` does: `Ok`, or the SDK's error code. Returns once the relay confirmed the changes
    /// the pairing wrote here.
    pub fn accept(&self, words: [&str; 2]) -> Result<(), String> {
        self.runtime
            .block_on(self.incoming.accept(words))
            .map_err(|e| format!("{:?}", e.code()))?;
        self.device.confirmed();
        Ok(())
    }
}

/// A runtime for one of the SDK's calls, which read Tokio's timers.
fn runtime() -> tokio::runtime::Runtime {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("a runtime for the SDK's call")
}

fn options(folder: &Path, url: &str) -> OpenOptions {
    OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .pairing()
        .relay(url)
}

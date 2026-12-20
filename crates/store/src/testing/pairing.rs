//! The other end of a pairing request without a scan, for the tests of `nxs member requests`
//! (RFC 0001, "Pairing through the relay"; RFC 0011, "The person accepts"): a new device or a pm
//! session that posts its request to an account's pairing mailbox at a relay
//! (`Account::request_pairing`), shows its fingerprint words, and learns what became of it.
//! nexus-flow builds this side in `nxs device join --words` and `nxs session request-pairing`;
//! until then the tests post the request here.

use std::path::Path;
use std::time::{Duration, Instant};

use nocentraldb::{Db, ErrorCode, OpenOptions, PairingRequest, PairingWait};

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

    /// The request's fingerprint as digits, as the accepting device shows it.
    pub fn fingerprint(&self) -> String {
        self.request.fingerprint().to_string()
    }

    /// The fingerprint word at `position`, counted from 1, as the person reads it from this
    /// side's screen.
    pub fn word(&self, position: usize) -> &'static str {
        self.request.fingerprint_words()[position - 1]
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
    /// Returns once the relay confirmed the changes the pairing wrote here, such as the spaces
    /// it added the new device to, so they reach the new device although this database closes.
    pub fn pair(&self, invitation: &str) -> Result<(), String> {
        let invitation: nocentraldb::Invitation = invitation
            .parse()
            .map_err(|e: nocentraldb::Error| e.to_string())?;
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime for the pairing");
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
    /// Accepts the first request in the account's pairing mailbox with the words `word` gives for
    /// its two positions, as `nxs member requests` does when the person types them: `Ok`, or the
    /// SDK's error code. Returns once the relay confirmed the changes the pairing wrote here.
    pub fn accept(&self, word: impl Fn(usize) -> String) -> Result<(), String> {
        self.answer(|incoming| async move {
            let [first, second] = incoming.challenge();
            let (first, second) = (word(first), word(second));
            incoming
                .accept([first.as_str(), second.as_str()])
                .await
                .map(|_| ())
        })
    }

    /// Declines the first request in the account's pairing mailbox: `Ok`, or the SDK's error code.
    pub fn decline(&self) -> Result<(), String> {
        self.answer(|incoming| async move { incoming.decline().await })
    }

    /// Follows the account's mailbox until a request arrives, within [`POSTING`], answers it with
    /// `answer`, and waits until the relay confirmed what that wrote here.
    fn answer<F, A>(&self, answer: A) -> Result<(), String>
    where
        A: FnOnce(nocentraldb::IncomingPairing) -> F,
        F: std::future::Future<Output = Result<(), nocentraldb::Error>>,
    {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("a runtime for the answer");
        runtime.block_on(async {
            let account = self.db.account();
            let requests = account
                .pairing_requests()
                .map_err(|e| format!("{:?}", e.code()))?;
            let _following = Box::pin(requests.subscribe());
            self.db.sync().resume().await;
            let until = Instant::now() + POSTING;
            let incoming = loop {
                if let Some(incoming) = requests.current().into_iter().next() {
                    break incoming;
                }
                if Instant::now() >= until {
                    return Err("no request arrived".to_owned());
                }
                tokio::time::sleep(Duration::from_millis(50)).await;
            };
            answer(incoming)
                .await
                .map_err(|e| format!("{:?}", e.code()))
        })?;
        let until = Instant::now() + POSTING;
        while self.db.sync().current().unconfirmed > 0 && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(20));
        }
        Ok(())
    }
}

fn options(folder: &Path, url: &str) -> OpenOptions {
    OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .pairing()
        .relay(url)
}

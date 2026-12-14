//! The other end of a pairing request without a scan, for the tests of `nxs member requests`
//! (RFC 0001, "Pairing through the relay"; RFC 0011, "The person accepts"): a new device or a pm
//! session that posts its request to an account's pairing mailbox at a relay
//! (`Account::request_pairing`), shows its fingerprint words, and learns what became of it.
//! nexus-flow builds this side in `nxs device join --words` and `nxs session request-pairing`;
//! until then the tests post the request here.

use std::path::Path;
use std::time::{Duration, Instant};

use nocentraldb::{Db, ErrorCode, OpenOptions, PairingRequest};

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

fn options(folder: &Path, url: &str) -> OpenOptions {
    OpenOptions::new(model::LOCK)
        .path(folder.join("db"))
        .key_file(folder.join("member.keys"))
        .pairing()
        .relay(url)
}

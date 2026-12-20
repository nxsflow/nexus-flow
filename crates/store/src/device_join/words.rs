//! This device's request to an account's pairing mailbox, answered with two typed words on a
//! device of the account (RFC 0001, "Pairing through the relay", "Two typed words, without a
//! camera"; RFC 0012, "Neither is a device yet"; NXS-573): the database waiting to be paired posts
//! its invitation (`Account::request_pairing`) and shows its fingerprint, and `nxs member requests`
//! on another device accepts it. Native only, like [`super::RelayWait`]: the SDK's wait reads
//! Tokio's timers, so it runs on a thread with a runtime of its own, and dropping the handle
//! withdraws the request at the relay.

use std::fmt;

use nocentraldb::Error as SdkError;
use tokio::sync::oneshot;

use crate::memory_pairing::PairingError;
use crate::opened::Opened;

/// This device's open request, from [`request_pairing`].
pub struct RelayRequest {
    words: Vec<String>,
    fingerprint: String,
    until: String,
    /// What became of the request: `Err(None)` once it was withdrawn.
    done: oneshot::Receiver<Result<(), Option<SdkError>>>,
    _cancel: oneshot::Sender<()>,
}

impl fmt::Debug for RelayRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelayRequest")
            .field("fingerprint", &self.fingerprint)
            .field("until", &self.until)
            .finish_non_exhaustive()
    }
}

/// Posts the invitation of the database `opened` runs on, waiting to be paired, to the pairing
/// mailbox of the account `identity`, 64 hex digits, at the relay it syncs through. The request is
/// open at the relay when this returns. A relay that holds no mailbox for the account is
/// [`PairingError::NoMailbox`]; a database already of an account, or whose wait or request is
/// still open, [`PairingError::NotAllowed`].
pub async fn request_pairing(
    opened: &Opened,
    identity: &str,
) -> Result<RelayRequest, PairingError> {
    let request = opened.db().account().request_pairing(identity).await?;
    let words = request
        .fingerprint_words()
        .iter()
        .map(|w| (*w).to_owned())
        .collect();
    let fingerprint = request.fingerprint().to_string();
    let until = rfc3339(request.until().as_millis());
    let (done_tx, done) = oneshot::channel();
    let (cancel, cancelled) = oneshot::channel::<()>();
    let started = std::thread::Builder::new()
        .name("nxs-device-request".to_owned())
        .spawn(move || {
            let Ok(runtime) = tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
            else {
                return;
            };
            let outcome = runtime.block_on(async {
                tokio::select! {
                    completed = request.completed() => completed.map(|_| ()).map_err(Some),
                    _ = cancelled => {
                        let _ = request.withdraw().await;
                        Err(None)
                    }
                }
            });
            let _ = done_tx.send(outcome);
        });
    // A thread that did not start dropped the sender with its closure, so the wait ends at once
    // without an answer, as a withdrawn request does.
    drop(started);
    Ok(RelayRequest {
        words,
        fingerprint,
        until,
        done,
        _cancel: cancel,
    })
}

impl RelayRequest {
    /// The request's fingerprint as 32 words, in order, two of which the person types on a device
    /// of the account.
    pub fn words(&self) -> &[String] {
        &self.words
    }

    /// The request's fingerprint as 60 digits in twelve blocks of five, as the accepting device
    /// shows it.
    pub fn fingerprint(&self) -> &str {
        &self.fingerprint
    }

    /// When the request lapses, by the relay's clock, in RFC 3339 UTC to the second.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// Waits until a device of the account accepted and the pairing completed: the database is
    /// then a device of that account. A declined request is [`PairingError::Declined`], one that
    /// lapsed or was withdrawn [`PairingError::Expired`].
    pub async fn completed(self) -> Result<(), PairingError> {
        match self.done.await {
            Ok(Ok(())) => Ok(()),
            Ok(Err(None)) | Err(_) => Err(PairingError::Expired),
            Ok(Err(Some(e))) => Err(PairingError::from(e)),
        }
    }
}

/// `millis` since the Unix epoch as RFC 3339 UTC, to the second.
fn rfc3339(millis: i64) -> String {
    jiff::Timestamp::from_second(millis.div_euclid(1000))
        .map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

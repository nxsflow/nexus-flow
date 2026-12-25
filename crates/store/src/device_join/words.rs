//! This device's request to an account's pairing mailbox, answered with two typed words on a
//! device of the account (RFC 0001, "Pairing through the relay", "Two typed words, without a
//! camera"; RFC 0012, "Neither is a device yet"; NXS-573, NXS-578): the database waiting to be
//! paired posts its invitation (`Account::request_pairing`); `nxs member requests` on another
//! device challenges it, this device shows its two words at the positions drawn there, and the
//! person types them into that device, which accepts it. Native only, like [`super::RelayWait`]: the SDK's wait reads
//! Tokio's timers, so it runs on a thread with a runtime of its own, and dropping the handle
//! withdraws the request at the relay.

use std::fmt;

use nocentraldb::Error as SdkError;
use tokio::sync::{mpsc, oneshot};

use crate::challenge::{self, Challenge};
use crate::memory_pairing::PairingError;
use crate::opened::Opened;

/// This device's open request, from [`request_pairing`].
pub struct RelayRequest {
    until: String,
    /// What becomes of the request, in order.
    steps: mpsc::UnboundedReceiver<Step>,
    _cancel: oneshot::Sender<()>,
}

/// What the request's thread reports, in order.
enum Step {
    Challenged(Challenge),
    /// What became of the request: `Err(None)` once it was withdrawn.
    Done(Result<(), Option<SdkError>>),
}

impl fmt::Debug for RelayRequest {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("RelayRequest")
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
    let until = rfc3339(request.until().as_millis());
    let (steps_tx, steps) = mpsc::unbounded_channel();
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
            let answered = async {
                let challenge = request.challenged().await.map_err(Some)?;
                let _ = steps_tx.send(Step::Challenged(challenge.into()));
                request.completed().await.map(|_| ()).map_err(Some)
            };
            let outcome = runtime.block_on(async {
                tokio::select! {
                    completed = answered => completed,
                    _ = cancelled => {
                        let _ = request.withdraw().await;
                        Err(None)
                    }
                }
            });
            let _ = steps_tx.send(Step::Done(outcome));
        });
    // A thread that did not start dropped the sender with its closure, so the wait ends at once
    // without an answer, as a withdrawn request does.
    drop(started);
    Ok(RelayRequest {
        until,
        steps,
        _cancel: cancel,
    })
}

impl RelayRequest {
    /// When the request lapses, by the relay's clock, in RFC 3339 UTC to the second.
    pub fn until(&self) -> &str {
        &self.until
    }

    /// Waits until a device of the account challenged the request, and gives the two positions it
    /// drew with this database's words at them, which the person types into that device. A
    /// request that closes unchallenged fails as [`RelayRequest::completed`] does.
    pub async fn challenged(&mut self) -> Result<Challenge, PairingError> {
        match self.steps.recv().await {
            Some(Step::Challenged(challenge)) => Ok(challenge),
            Some(Step::Done(done)) => Err(self.ended(done)),
            None => Err(PairingError::Expired { reason: None }),
        }
    }

    /// Waits until a device of the account accepted and the pairing completed: the database is
    /// then a device of that account. A declined request is [`PairingError::Declined`], one that
    /// lapsed after 10 minutes [`PairingError::Lapsed`], one that ended without NoCentralDB's word,
    /// such as one this side stopped waiting for, [`PairingError::Expired`].
    pub async fn completed(mut self) -> Result<(), PairingError> {
        loop {
            match self.steps.recv().await {
                Some(Step::Challenged(_)) => continue,
                Some(Step::Done(done)) => return done.map_err(|e| self.ended(Err(e))),
                None => return Err(PairingError::Expired { reason: None }),
            }
        }
    }

    fn ended(&self, done: Result<(), Option<SdkError>>) -> PairingError {
        match done {
            Ok(()) => PairingError::Expired { reason: None },
            Err(None) => PairingError::Expired { reason: None },
            Err(Some(e)) => challenge::refused(e).into(),
        }
    }
}

/// `millis` since the Unix epoch as RFC 3339 UTC, to the second.
fn rfc3339(millis: i64) -> String {
    jiff::Timestamp::from_second(millis.div_euclid(1000))
        .map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

//! pm's request without a scan (RFC 0011, "Joining the person's account without a scan";
//! NoCentralDB RFC 0019, "A request without a scan"): pm's session, waiting to be paired and
//! syncing through a relay, posts its invitation to the account's pairing mailbox there
//! (`Account::request_pairing`), waits until a device of the account challenged it, shows its two
//! words at the positions that device drew (NoCentralDB 0.7, NXS-578), and waits until the device
//! answered. Once it accepted, pm holds the account's certificate, and its invitation carries it,
//! which the device adds with `nxs member add --role pm`.
//!
//! The SDK keeps the open request in this process, not on disk, so the handle [`request`] returns
//! must live until the request is answered, declined or lapsed. The SDK's wait reads Tokio's
//! timers, so it runs on a thread with a runtime of its own, whatever runs the caller's futures;
//! a wait bounded by a timeout that runs out, or a handle dropped while it waits, withdraws the
//! request at the relay.

use std::time::{Duration, Instant};

use nocentraldb::{ErrorCode, PairingRequest};
use tokio::sync::{mpsc, oneshot};

use super::{SessionError, Started};
use crate::challenge::{Challenge, Closed};
use crate::id::SessionId;
use crate::open::InitError;
use crate::opened::Opened;

/// pm's request, posted and waiting for a device of the account (RFC 0011, the `waiting` line).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PairingWaiting {
    /// The session's id, as `NXS_SESSION` names it.
    pub session: SessionId,
    /// When the request lapses, by the relay's clock, in RFC 3339 UTC to the second.
    pub until: String,
}

/// What becomes of pm's request, in order: [`PairingEvent::Waiting`] at once, then
/// [`PairingEvent::Challenged`] once a device of the account challenged it, then
/// [`PairingEvent::Paired`] once that device accepted.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PairingEvent {
    /// The request is posted, and waits.
    Waiting(PairingWaiting),
    /// A device of the account challenged the request: the session shows these two words, at
    /// their positions, and the person types them into that device (RFC 0011, the `challenged`
    /// line).
    Challenged {
        session: SessionId,
        challenge: Challenge,
    },
    /// A device of the account accepted: the session with its invitation, which now carries the
    /// account's certificate, as `nxs session complete-pairing` gives it.
    Paired(Started),
}

/// pm's open request, from [`request`]: the events of what becomes of it, one by one.
pub struct PairingRequested<'a> {
    opened: &'a Opened,
    session: SessionId,
    waiting: Option<PairingWaiting>,
    wait: Wait,
}

impl std::fmt::Debug for PairingRequested<'_> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PairingRequested")
            .field("session", &self.session)
            .finish_non_exhaustive()
    }
}

/// Where the request stands between two events.
enum Wait {
    /// Posted, and nothing waits for it yet.
    Posted {
        request: PairingRequest,
        deadline: Option<Instant>,
    },
    /// The wait runs on its thread: what becomes of the request arrives on `events`, and dropping
    /// `cancel` withdraws it.
    Waiting {
        events: mpsc::UnboundedReceiver<Step>,
        _cancel: oneshot::Sender<()>,
    },
    /// The last event was given.
    Over,
}

/// What the wait's thread reports, in order.
enum Step {
    /// A device of the account challenged the request.
    Challenged(Challenge),
    /// The wait ended.
    Done(Result<(), Outcome>),
}

/// Why the wait ended without a pairing.
enum Outcome {
    /// The SDK's error.
    Sdk(nocentraldb::Error),
    /// The timeout ran out, and the request was withdrawn.
    TimedOut,
}

/// Posts the invitation of the pm session whose member's database `opened` is to the pairing
/// mailbox of the account `identity`, 64 hex digits, at the session's relay, and returns the
/// handle whose events say what becomes of it. `timeout` bounds the wait for an answer, from
/// the moment the request is posted; once it runs out, the request is withdrawn and the wait
/// fails with [`SessionError::Expired`], without a reason.
///
/// The device's member is no session, a role session is added by pm and never paired, and a pm
/// paired already is no longer waiting; each is refused before anything reaches the relay. A
/// session that syncs through no relay, or whose request is open already, is refused by the SDK.
pub async fn request<'a>(
    opened: &'a Opened,
    identity: &str,
    timeout: Option<Duration>,
) -> Result<PairingRequested<'a>, SessionError> {
    let session = opened.session().cloned().ok_or(SessionError::NotASession)?;
    if !opened.session_files().is_some_and(|files| files.is_agent()) {
        return Err(SessionError::RoleSession { session });
    }
    if opened.db().account().identity().is_some() {
        return Err(SessionError::NotWaiting { session });
    }
    let request = opened
        .db()
        .account()
        .request_pairing(identity)
        .await
        .map_err(|e| refused(e, &session))?;
    let waiting = PairingWaiting {
        session: session.clone(),
        until: rfc3339(request.until().as_millis()),
    };
    let deadline = timeout.map(|t| Instant::now() + t);
    Ok(PairingRequested {
        opened,
        session,
        waiting: Some(waiting),
        wait: Wait::Posted { request, deadline },
    })
}

impl PairingRequested<'_> {
    /// The next event: [`PairingEvent::Waiting`] first, then [`PairingEvent::Challenged`], then
    /// [`PairingEvent::Paired`] or the reason it was not paired; `None` once the last was given.
    pub async fn next(&mut self) -> Option<Result<PairingEvent, SessionError>> {
        if let Some(waiting) = self.waiting.take() {
            return Some(Ok(PairingEvent::Waiting(waiting)));
        }
        match std::mem::replace(&mut self.wait, Wait::Over) {
            Wait::Over => None,
            Wait::Posted { request, deadline } => {
                self.wait = spawn(request, deadline);
                Some(self.answered().await)
            }
            waiting @ Wait::Waiting { .. } => {
                self.wait = waiting;
                Some(self.answered().await)
            }
        }
    }

    /// Withdraws the request, and returns once the relay took the withdrawal or refused it; a
    /// request that was answered or lapsed already is left as it is.
    pub async fn withdraw(mut self) {
        let wait = match std::mem::replace(&mut self.wait, Wait::Over) {
            Wait::Posted { request, .. } => spawn(request, Some(Instant::now())),
            Wait::Over => return,
            waiting => waiting,
        };
        let Wait::Waiting {
            mut events,
            _cancel,
        } = wait
        else {
            return;
        };
        drop(_cancel);
        while let Some(step) = events.recv().await {
            if matches!(step, Step::Done(_)) {
                return;
            }
        }
    }

    /// Waits for the wait's thread, and gives the challenge, the paired session or why it was
    /// not paired.
    async fn answered(&mut self) -> Result<PairingEvent, SessionError> {
        let Wait::Waiting { events, .. } = &mut self.wait else {
            unreachable!("the wait runs");
        };
        let step = events.recv().await;
        if let Some(Step::Challenged(challenge)) = step {
            return Ok(PairingEvent::Challenged {
                session: self.session.clone(),
                challenge,
            });
        }
        self.wait = Wait::Over;
        match step {
            Some(Step::Done(Ok(()))) => {}
            Some(Step::Done(Err(Outcome::TimedOut))) => {
                return Err(SessionError::Expired { reason: None })
            }
            Some(Step::Done(Err(Outcome::Sdk(e)))) => return Err(refused(e, &self.session)),
            Some(Step::Challenged(_)) | None => {
                return Err(SessionError::Open(InitError::Database {
                    message: "the wait for the pairing request's answer ended without one"
                        .to_owned(),
                }))
            }
        }
        let invitation = self.opened.db().invitation().await.to_string();
        Ok(PairingEvent::Paired(Started {
            session: self.session.clone(),
            member: self.opened.db().member().to_string(),
            invitation,
        }))
    }
}

/// Starts the wait for `request`'s answer on a thread with a runtime of its own, bounded by
/// `deadline`; the request is withdrawn once the deadline passes or the handle is dropped.
fn spawn(request: PairingRequest, deadline: Option<Instant>) -> Wait {
    let (steps, events) = mpsc::unbounded_channel();
    let (cancel, cancelled) = oneshot::channel::<()>();
    let started = std::thread::Builder::new()
        .name("nxs-pairing-request".to_owned())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_time()
                .build()
            {
                Ok(runtime) => runtime,
                Err(_) => return,
            };
            let outcome = runtime.block_on(wait(&request, deadline, cancelled, &steps));
            let _ = steps.send(Step::Done(outcome));
        });
    // A thread that did not start dropped the sender with its closure, so the wait ends at once
    // without an answer.
    drop(started);
    Wait::Waiting {
        events,
        _cancel: cancel,
    }
}

/// Waits for `request`'s challenge, which it reports on `steps`, and its answer, until
/// `deadline`, or until `cancelled` ends; either withdraws it.
async fn wait(
    request: &PairingRequest,
    deadline: Option<Instant>,
    cancelled: oneshot::Receiver<()>,
    steps: &mpsc::UnboundedSender<Step>,
) -> Result<(), Outcome> {
    let answered = async {
        let challenge = request.challenged().await.map_err(Outcome::Sdk)?;
        let _ = steps.send(Step::Challenged(challenge.into()));
        request.completed().await.map(|_| ()).map_err(Outcome::Sdk)
    };
    let lapse = async {
        match deadline {
            Some(deadline) => tokio::time::sleep_until(deadline.into()).await,
            None => std::future::pending().await,
        }
    };
    tokio::select! {
        completed = answered => completed,
        () = lapse => {
            let _ = request.withdraw().await;
            Err(Outcome::TimedOut)
        }
        _ = cancelled => {
            let _ = request.withdraw().await;
            Err(Outcome::TimedOut)
        }
    }
}

/// The SDK's refusal of pm's request, as the session's error.
fn refused(e: nocentraldb::Error, session: &SessionId) -> SessionError {
    match e.code() {
        ErrorCode::UnknownMailbox => SessionError::NoMailbox,
        ErrorCode::InvalidCertificate => SessionError::MailboxDoesNotHold {
            message: e.to_string(),
        },
        ErrorCode::PairingDeclined => SessionError::Declined,
        ErrorCode::PairingExpired => SessionError::Expired {
            reason: Closed::of(&e),
        },
        ErrorCode::InvalidValue => SessionError::Pairing {
            message: e.to_string(),
        },
        ErrorCode::NotAllowed => SessionError::NotAllowed {
            session: session.clone(),
            message: e.to_string(),
        },
        _ => SessionError::Open(InitError::from(e)),
    }
}

/// `millis` since the Unix epoch as RFC 3339 UTC, to the second.
fn rfc3339(millis: i64) -> String {
    jiff::Timestamp::from_second(millis.div_euclid(1000))
        .map(|t| t.strftime("%Y-%m-%dT%H:%M:%SZ").to_string())
        .unwrap_or_default()
}

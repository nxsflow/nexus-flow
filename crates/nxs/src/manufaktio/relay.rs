//! The relay function `nxs` passes to `Engine::with_relay` on a device or a session signed in to
//! manufakt.io (RFC 0001, "Sync", **A token-gated relay.**, **The backend's three calls.**;
//! NXS-403; RFC 0011, "Reaching manufakt.io's relay"; NXS-404): before each connect it gives the
//! stage's relay URL with a relay token from `relayApi.token` as `?access_token=`, keeping a token
//! until 60 seconds before it ends; the admission function asks `relayApi.admission`. A token goes
//! only to the relay of the stage the member signed in to. A device calls the backend with the
//! access token its key store's refresh token renews ([`Signed`]), a session with the one its
//! sign-in file holds ([`SessionSigned`]); the function is the same.
//!
//! A 403 from `relayApi.token`, a second 401 after a renewal, a refresh the broker refuses, or no
//! sign-in (no refresh token in the key store, no sign-in file, or a session's sign-in to another
//! stage) means the person must sign in again: the function answers `SignInRequired` with the
//! reason, which names the cause (NXS-503), and it records `sign_in = "required"` in the member's
//! settings, `device.toml` or the session's `member.toml`, so `nxs sync --status` reports it
//! without the network. A key store that cannot be read answers `KeyStore` with the key store's
//! reason and records nothing: signing in again does not fix it. A 503, a 500 or an unreachable
//! backend answers `Unavailable`, which the SDK tries again after its backoff.
//!
//! Each call of `relayApi.admission` records how it ended in `admission.toml` beside the member's
//! settings, best effort: `issued`, `refused` with the backend's HTTP status and error name, or
//! `unavailable`; never the identity or the admission's text, so `nxs sync --status` reports it
//! without the network in its markdown and on its screen, not in its JSON (NXS-502, NXS-394).
//!
//! A 409 `RelayAdmissionOtherIdentity` from `relayApi.admission` means the backend knows another
//! account of the person: the space stays refused, and the token remembers it, so `nxs sync`'s
//! `refused` says to run `nxs sign-in`, which reports `pair` and `left_behind` (NXS-408).
//!
//! The backend is asked over blocking HTTP on a thread of its own, so the SDK's sync thread is
//! never blocked, and the SDK's 30 s bound on each call still holds.

use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::task::{Context, Poll, Waker};
use std::thread;
use std::time::{SystemTime, UNIX_EPOCH};

use nexus_flow_facade::{
    record_admission, record_session_admission, record_session_sign_in, record_sign_in, Admission,
    AdmissionOutcome, Options, RelayError, SessionId, SignIn,
};
use serde_json::json;

use super::backend::BackendError;
use super::session::SessionSignIn;
use super::session_tokens::SessionSigned;
use super::tokens::{Bearer, CallError, Signed};
use super::{Host, KeyStoreError, SignInItem, Stage};

/// The name of the backend's 409 for an admission of a second account of the person.
const OTHER_IDENTITY: &str = "RelayAdmissionOtherIdentity";

/// The backend's method that gives a relay token.
const TOKEN: &str = "relayApi.token";

/// The backend's method that gives an admission.
const ADMISSION: &str = "relayApi.admission";

/// How long before its end a relay token is no longer used, in milliseconds.
const MARGIN_MS: u64 = 60_000;

/// Records what a renewal of the relay token found in the member's settings.
type Record = Box<dyn Fn(SignIn) + Send + Sync>;

/// Records how a call of `relayApi.admission` ended in the member's settings.
type RecordAdmission = Box<dyn Fn(Admission) + Send + Sync>;

/// The relay token of a signed-in device or session, and where to record what its renewal found.
pub struct RelayToken {
    signed: Box<dyn Bearer>,
    record: Record,
    record_admission: RecordAdmission,
    /// How this process's last call of `relayApi.admission` ended.
    admission: Mutex<Option<Admission>>,
    cached: Mutex<Option<(String, u64)>>,
    /// Whether the backend refused an admission with 409 `RelayAdmissionOtherIdentity`.
    other_identity: AtomicBool,
}

impl RelayToken {
    /// The relay token of the device signed in to `stage`, whose settings `options` names.
    pub fn new(host: Arc<dyn Host>, stage: Stage, options: Options) -> Arc<RelayToken> {
        let admitted = options.clone();
        let record = move |sign_in| {
            let _ = record_sign_in(&options, sign_in);
        };
        let item = SignInItem::of(&stage.name, &admitted.data);
        let record_admission = move |admission| record_admission(&admitted, admission);
        Self::of(
            Box::new(Signed::new(host, stage, item)),
            Box::new(record),
            Box::new(record_admission),
        )
    }

    /// The relay token of the session `session`, signed in to `stage` with the sign-in file
    /// `sign_in`, in the data directory `options` names.
    pub fn session(
        host: Arc<dyn Host>,
        stage: Stage,
        sign_in: SessionSignIn,
        options: Options,
        session: SessionId,
    ) -> Arc<RelayToken> {
        let (admitted, admitted_session) = (options.clone(), session.clone());
        let record = move |sign_in| {
            let _ = record_session_sign_in(&options, &session, sign_in);
        };
        let record_admission = move |admission| {
            let _ = record_session_admission(&admitted, &admitted_session, admission);
        };
        let signed = SessionSigned::new(host, stage, sign_in);
        Self::of(
            Box::new(signed),
            Box::new(record),
            Box::new(record_admission),
        )
    }

    fn of(
        signed: Box<dyn Bearer>,
        record: Record,
        record_admission: RecordAdmission,
    ) -> Arc<RelayToken> {
        Arc::new(RelayToken {
            signed,
            record,
            record_admission,
            admission: Mutex::new(None),
            cached: Mutex::new(None),
            other_identity: AtomicBool::new(false),
        })
    }

    /// The relay function: the stage's relay URL with a fresh token.
    pub fn url(self: &Arc<Self>) -> impl Future<Output = Result<String, RelayError>> {
        let token = Arc::clone(self);
        off_thread(move || token.url_now())
    }

    /// The admission function: an admission for the account `identity`.
    pub fn admission(
        self: &Arc<Self>,
        identity: String,
    ) -> impl Future<Output = Result<String, RelayError>> {
        let token = Arc::clone(self);
        off_thread(move || {
            let answer = token
                .signed
                .call(ADMISSION, &[json!({ "identity": identity })]);
            let admission = match &answer {
                Ok(answer) => answer["admission"].as_str().map(str::to_owned),
                Err(_) => None,
            };
            if let Some(outcome) = outcome(&answer, admission.is_some()) {
                (token.record_admission)(outcome.clone());
                *token.admission.lock().unwrap() = Some(outcome);
            }
            let answer = answer.map_err(|e| {
                if matches!(&e, CallError::Backend(BackendError::Status(409, name)) if name == OTHER_IDENTITY)
                {
                    token.other_identity.store(true, Ordering::Relaxed);
                }
                lapse(ADMISSION, e)
            });
            answer.and(admission.ok_or(RelayError::Unavailable))
        })
    }

    /// How this process's last call of `relayApi.admission` ended, when it made one.
    pub fn last_admission(&self) -> Option<Admission> {
        self.admission.lock().unwrap().clone()
    }

    /// Whether the backend refused an admission because it knows another account of the person.
    pub fn other_identity(&self) -> bool {
        self.other_identity.load(Ordering::Relaxed)
    }

    fn url_now(&self) -> Result<String, RelayError> {
        let answer = self.token();
        let sign_in = match &answer {
            Ok(_) => Some(SignIn::SignedIn),
            Err(RelayError::SignInRequired(_)) => Some(SignIn::Required),
            Err(
                RelayError::KeyStore(_)
                | RelayError::KeyStoreAccessDenied(_)
                | RelayError::Unavailable,
            ) => None,
        };
        if let Some(sign_in) = sign_in {
            (self.record)(sign_in);
        }
        let token = answer?;
        let encoded: String = url::form_urlencoded::byte_serialize(token.as_bytes()).collect();
        Ok(format!(
            "{}?access_token={encoded}",
            self.signed.stage().relay
        ))
    }

    /// A relay token that holds for at least another minute: the cached one, or a new one.
    fn token(&self) -> Result<String, RelayError> {
        let now = now_ms();
        if let Some((token, ends)) = self.cached.lock().unwrap().clone() {
            if fresh(ends, now) {
                return Ok(token);
            }
        }
        let answer = self.signed.call(TOKEN, &[]).map_err(|e| lapse(TOKEN, e))?;
        let token = answer["accessToken"]
            .as_str()
            .ok_or(RelayError::Unavailable)?
            .to_owned();
        let ends = answer["expiresAt"].as_u64().unwrap_or(0);
        *self.cached.lock().unwrap() = Some((token.clone(), ends));
        Ok(token)
    }
}

/// How a call of `relayApi.admission` that answered `answer` ended, where `admitted` says whether
/// its answer held an admission: issued, refused with the backend's status and error name, or
/// unavailable. A call that never reached the backend, for want of a sign-in or a key store,
/// records nothing: `sign_in` and the sync's error say that (NXS-502).
fn outcome(answer: &Result<serde_json::Value, CallError>, admitted: bool) -> Option<Admission> {
    let (outcome, status, error) = match answer {
        Ok(_) if admitted => (AdmissionOutcome::Issued, None, None),
        Ok(_) => (AdmissionOutcome::Unavailable, None, None),
        Err(CallError::Backend(BackendError::Status(status, name))) => (
            AdmissionOutcome::Refused,
            Some(*status),
            Some(error_name(name)),
        ),
        Err(CallError::Backend(BackendError::Unreachable(_)) | CallError::Unavailable(_)) => {
            (AdmissionOutcome::Unavailable, None, None)
        }
        Err(CallError::SignInRequired(_) | CallError::KeyStore(_)) => return None,
    };
    Some(Admission {
        outcome,
        status,
        error,
    })
}

/// The backend's error name as nxs records it: at most 64 of its letters, digits, `_`, `.` and
/// `-`, so that no text of the backend's beyond a name reaches the settings.
fn error_name(name: &str) -> String {
    name.chars()
        .filter(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
        .take(64)
        .collect()
}

/// Whether a token that ends at `ends` holds at `now` for at least [`MARGIN_MS`] more.
fn fresh(ends: u64, now: u64) -> bool {
    now.saturating_add(MARGIN_MS) < ends
}

/// What a failed call of `method` means for the relay: sign in again, mend the key store, or try
/// again later. The reason names the cause (NXS-503).
fn lapse(method: &str, e: CallError) -> RelayError {
    match e {
        CallError::SignInRequired(why) => RelayError::SignInRequired(why),
        CallError::KeyStore(e @ KeyStoreError::Refused { .. }) => {
            RelayError::KeyStoreAccessDenied(e.to_string())
        }
        CallError::KeyStore(e) => RelayError::KeyStore(e.to_string()),
        CallError::Backend(BackendError::Status(403, name)) => RelayError::SignInRequired(format!(
            "manufakt.io's backend answered 403 {name} to {method}"
        )),
        CallError::Unavailable(_) | CallError::Backend(_) => RelayError::Unavailable,
    }
}

fn now_ms() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_millis() as u64)
}

/// The result of `work`, run on a thread of its own, as a future.
fn off_thread<T: Send + 'static>(
    work: impl FnOnce() -> T + Send + 'static,
) -> impl Future<Output = T> {
    let slot = Arc::new(Mutex::new((None, None::<Waker>)));
    let filled = Arc::clone(&slot);
    thread::spawn(move || {
        let value = work();
        let mut slot = filled.lock().unwrap();
        slot.0 = Some(value);
        if let Some(waker) = slot.1.take() {
            waker.wake();
        }
    });
    OffThread { slot }
}

struct OffThread<T> {
    slot: Arc<Mutex<(Option<T>, Option<Waker>)>>,
}

impl<T> Future for OffThread<T> {
    type Output = T;

    fn poll(self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<T> {
        let mut slot = self.slot.lock().unwrap();
        match slot.0.take() {
            Some(value) => Poll::Ready(value),
            None => {
                slot.1 = Some(cx.waker().clone());
                Poll::Pending
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_token_is_kept_until_sixty_seconds_before_it_ends() {
        let ends = 1_000_000;
        assert!(fresh(ends, ends - 60_001));
        assert!(!fresh(ends, ends - 60_000));
        assert!(!fresh(ends, ends + 1));
    }
}

//! A token-gated relay (RFC 0001, "Sync", **A token-gated relay.**): the relay a member's
//! database syncs through, given by a function the SDK calls before each connect
//! (`OpenOptions::relay_with`), so a short-lived token in the URL is renewed whenever the SDK
//! reconnects, and a second function that fetches an admission for the account's identity when
//! the relay refuses a space's genesis (`OpenOptions::admission`; NoCentralDB RFC 0015).
//!
//! The SDK drops what a relay function failed with. So that `nxs sync` can fail at once when the
//! person must sign in again ("When the sign-in lapses"), [`TokenRelay`] keeps what the last call
//! of the URL function answered: a call that answered [`RelayError::SignInRequired`] marks the
//! relay until a later call gives a URL, and `crate::sync::wait` ends on that mark.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use nocentraldb::OpenOptions;

/// Why a relay function gave no URL, or no admission.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RelayError {
    /// The device is not signed in, or the broker or the backend refused its sign-in: the person
    /// must sign in again before the relay takes the member's changes.
    SignInRequired,
    /// The backend could not be reached or did not answer; the SDK tries again after its backoff.
    Unavailable,
}

impl fmt::Display for RelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelayError::SignInRequired => f.write_str("the sign-in is gone"),
            RelayError::Unavailable => f.write_str("the backend did not answer"),
        }
    }
}

impl std::error::Error for RelayError {}

/// What a relay function answers, boxed: its future need not be `Send`, since the SDK runs it on
/// its own sync thread.
type Answer = Pin<Box<dyn Future<Output = Result<String, RelayError>>>>;

/// The relay functions of a member's database.
#[derive(Clone)]
pub struct TokenRelay {
    url: Arc<dyn Fn() -> Answer + Send + Sync>,
    admission: Arc<dyn Fn(String) -> Answer + Send + Sync>,
    sign_in_required: Arc<AtomicBool>,
}

impl TokenRelay {
    /// The relay `url` gives before each connect, with a fresh token in its query string, whose
    /// admissions `admission` fetches for the account's identity.
    pub fn new<U, UF, A, AF>(url: U, admission: A) -> TokenRelay
    where
        U: Fn() -> UF + Send + Sync + 'static,
        UF: Future<Output = Result<String, RelayError>> + 'static,
        A: Fn(String) -> AF + Send + Sync + 'static,
        AF: Future<Output = Result<String, RelayError>> + 'static,
    {
        TokenRelay {
            url: Arc::new(move || Box::pin(url())),
            admission: Arc::new(move |identity| Box::pin(admission(identity))),
            sign_in_required: Arc::new(AtomicBool::new(false)),
        }
    }

    /// Whether the last call of the URL function answered that the person must sign in again.
    pub(crate) fn sign_in_required(&self) -> bool {
        self.sign_in_required.load(Ordering::SeqCst)
    }

    /// `options`, syncing through this relay.
    pub(crate) fn options(&self, options: OpenOptions) -> OpenOptions {
        let (url, mark) = (Arc::clone(&self.url), Arc::clone(&self.sign_in_required));
        let admission = Arc::clone(&self.admission);
        options
            .relay_with(move || {
                let (answer, mark) = (url(), Arc::clone(&mark));
                async move {
                    let answer = answer.await;
                    mark.store(answer == Err(RelayError::SignInRequired), Ordering::SeqCst);
                    answer
                }
            })
            .admission(move |identity| admission(identity))
    }
}

impl fmt::Debug for TokenRelay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenRelay")
            .field("sign_in_required", &self.sign_in_required())
            .finish_non_exhaustive()
    }
}

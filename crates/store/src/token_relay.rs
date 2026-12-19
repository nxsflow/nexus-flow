//! A token-gated relay (RFC 0001, "Sync", **A token-gated relay.**): the relay a member's
//! database syncs through, given by a function the SDK calls before each connect
//! (`OpenOptions::relay_with`), so a short-lived token in the URL is renewed whenever the SDK
//! reconnects, and a second function that fetches an admission for the account's identity when
//! the relay refuses a space's genesis (`OpenOptions::admission`; NoCentralDB RFC 0015).
//!
//! The SDK drops what a relay function failed with. So that `nxs sync` can fail at once when the
//! person must sign in again ("When the sign-in lapses"), or when the key store that holds the
//! sign-in cannot be read, [`TokenRelay`] keeps what the last call of the URL function answered: a
//! call that answered [`RelayError::SignInRequired`], [`RelayError::KeyStore`] or
//! [`RelayError::KeyStoreAccessDenied`] marks the relay,
//! with its reason, until a later call gives a URL, and `crate::sync::wait` ends on that mark.

use std::fmt;
use std::future::Future;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use nocentraldb::OpenOptions;

/// Why a relay function gave no URL, or no admission.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RelayError {
    /// The device is not signed in, or the broker or the backend refused its sign-in: the person
    /// must sign in again before the relay takes the member's changes. The reason names which
    /// (NXS-503), such as the status and method the backend answered with, or the broker's
    /// refusal.
    SignInRequired(String),
    /// The key store that holds the sign-in could not be read, for this reason: signing in again
    /// does not help (NXS-503).
    KeyStore(String),
    /// The key store holds the sign-in but refuses it to this build, for this reason, which names
    /// the item and what to do; signing in again does not help (NXS-576).
    KeyStoreAccessDenied(String),
    /// The backend could not be reached or did not answer; the SDK tries again after its backoff.
    Unavailable,
}

impl fmt::Display for RelayError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            RelayError::SignInRequired(reason) => write!(f, "the sign-in is gone: {reason}"),
            RelayError::KeyStore(reason) | RelayError::KeyStoreAccessDenied(reason) => {
                f.write_str(reason)
            }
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
    /// What the last call of the URL function failed with, when it means no retry helps.
    lapse: Arc<Mutex<Option<RelayError>>>,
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
            lapse: Arc::new(Mutex::new(None)),
        }
    }

    /// What the last call of the URL function answered, when the person must sign in again or
    /// the key store cannot be read: [`RelayError::SignInRequired`], [`RelayError::KeyStore`] or
    /// [`RelayError::KeyStoreAccessDenied`].
    pub(crate) fn lapse(&self) -> Option<RelayError> {
        self.lapse.lock().unwrap().clone()
    }

    /// `options`, syncing through this relay.
    pub(crate) fn options(&self, options: OpenOptions) -> OpenOptions {
        let (url, mark) = (Arc::clone(&self.url), Arc::clone(&self.lapse));
        let admission = Arc::clone(&self.admission);
        options
            .relay_with(move || {
                let (answer, mark) = (url(), Arc::clone(&mark));
                async move {
                    let answer = answer.await;
                    *mark.lock().unwrap() = match &answer {
                        Err(
                            e @ (RelayError::SignInRequired(_)
                            | RelayError::KeyStore(_)
                            | RelayError::KeyStoreAccessDenied(_)),
                        ) => Some(e.clone()),
                        _ => None,
                    };
                    answer
                }
            })
            .admission(move |identity| admission(identity))
    }
}

impl fmt::Debug for TokenRelay {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("TokenRelay")
            .field("lapse", &self.lapse())
            .finish_non_exhaustive()
    }
}

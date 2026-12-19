//! The tokens of a device signed in to manufakt.io (RFC 0001, "Sync"): the refresh token in the
//! key store, the access token only in this process's memory. A backend call that answers 401
//! renews the access token with the refresh token and is tried once more; a refresh token the
//! broker refuses, or none in the key store, means the person must sign in again.
//!
//! [`Bearer`] is what the relay function needs of a sign-in: calls to the stage's backend with its
//! access token. A device's is [`Signed`]; a session's, from its sign-in file, is
//! [`super::session_tokens::SessionSigned`] (RFC 0011, "Reaching manufakt.io's relay").

use std::fmt;
use std::sync::{Arc, Mutex};

use serde_json::Value;

use super::backend::{self, BackendError};
use super::broker::{self, BrokerError, Endpoints};
use super::{Host, KeyStoreError, SignInItem, Stage};

/// Why a signed-in call could not be made.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CallError {
    /// The device is not signed in, or the broker refused its refresh token or the backend its
    /// renewed access token: run `nxs sign-in` again.
    SignInRequired(String),
    /// The broker could not be reached to renew the access token.
    Unavailable(String),
    /// The key store could not be reached.
    KeyStore(KeyStoreError),
    /// The backend answered with an error other than 401, or could not be reached.
    Backend(BackendError),
}

impl fmt::Display for CallError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            CallError::SignInRequired(why) => write!(f, "{why}: run nxs sign-in again"),
            CallError::Unavailable(why) => f.write_str(why),
            CallError::KeyStore(e) => e.fmt(f),
            CallError::Backend(e) => e.fmt(f),
        }
    }
}

/// A sign-in to one stage that calls the stage's backend with its access token.
pub trait Bearer: Send + Sync {
    /// The stage it is signed in to.
    fn stage(&self) -> &Stage;
    /// Calls `method` at the backend, renewing the access token once on a 401.
    fn call(&self, method: &str, args: &[Value]) -> Result<Value, CallError>;
}

impl Bearer for Signed {
    fn stage(&self) -> &Stage {
        Signed::stage(self)
    }

    fn call(&self, method: &str, args: &[Value]) -> Result<Value, CallError> {
        Signed::call(self, method, args)
    }
}

/// A device's sign-in to one stage.
pub struct Signed {
    host: Arc<dyn Host>,
    stage: Stage,
    /// The key store item that holds the sign-in's refresh token.
    item: SignInItem,
    endpoints: Mutex<Option<Endpoints>>,
    access: Mutex<Option<String>>,
}

impl Signed {
    /// The sign-in to `stage` whose refresh token `item` holds, with no access token yet: the
    /// first call renews one.
    pub fn new(host: Arc<dyn Host>, stage: Stage, item: SignInItem) -> Signed {
        Signed {
            host,
            stage,
            item,
            endpoints: Mutex::new(None),
            access: Mutex::new(None),
        }
    }

    /// The sign-in just made, whose refresh token goes into `item`, holding its access token.
    pub fn signed_in(
        host: Arc<dyn Host>,
        stage: Stage,
        item: SignInItem,
        endpoints: Endpoints,
        access: String,
    ) -> Signed {
        Signed {
            host,
            stage,
            item,
            endpoints: Mutex::new(Some(endpoints)),
            access: Mutex::new(Some(access)),
        }
    }

    pub fn stage(&self) -> &Stage {
        &self.stage
    }

    /// The key store item that holds the sign-in's refresh token.
    pub fn item(&self) -> &SignInItem {
        &self.item
    }

    /// Calls `method` at the backend, renewing the access token once on a 401.
    pub fn call(&self, method: &str, args: &[Value]) -> Result<Value, CallError> {
        let cached = self.access.lock().unwrap().clone();
        let access = match cached {
            Some(access) => access,
            None => self.renew()?,
        };
        match backend::call(&self.stage, &access, method, args) {
            Err(BackendError::Status(401, _)) => {}
            other => return other.map_err(CallError::Backend),
        }
        let access = self.renew()?;
        match backend::call(&self.stage, &access, method, args) {
            Err(BackendError::Status(401, _)) => Err(CallError::SignInRequired(format!(
                "manufakt.io's backend answered 401 to {method} again after the sign-in was renewed"
            ))),
            other => other.map_err(CallError::Backend),
        }
    }

    /// A fresh access token from the refresh token in the key store, kept in memory.
    fn renew(&self) -> Result<String, CallError> {
        let refresh = self
            .host
            .refresh_token(&self.item)
            .map_err(CallError::KeyStore)?
            .ok_or_else(|| {
                CallError::SignInRequired(format!(
                    "this device is not signed in to manufakt.io's {} stage",
                    self.stage.name
                ))
            })?;
        let endpoints = self.endpoints()?;
        let tokens = broker::refresh(&self.stage, &endpoints, &refresh).map_err(|e| match e {
            BrokerError::Refused(why) => {
                CallError::SignInRequired(format!("the broker refused the sign-in ({why})"))
            }
            other => CallError::Unavailable(other.to_string()),
        })?;
        if let Some(rotated) = tokens.refresh_token.as_deref().filter(|r| *r != refresh) {
            self.host
                .keep_refresh_token(&self.item, rotated)
                .map_err(CallError::KeyStore)?;
        }
        *self.access.lock().unwrap() = Some(tokens.access_token.clone());
        Ok(tokens.access_token)
    }

    fn endpoints(&self) -> Result<Endpoints, CallError> {
        let mut cached = self.endpoints.lock().unwrap();
        if let Some(endpoints) = cached.as_ref() {
            return Ok(endpoints.clone());
        }
        let endpoints =
            broker::discover(&self.stage).map_err(|e| CallError::Unavailable(e.to_string()))?;
        *cached = Some(endpoints.clone());
        Ok(endpoints)
    }
}

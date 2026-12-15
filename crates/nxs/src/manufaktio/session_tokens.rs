//! The calls a session signed in to manufakt.io makes to the stage's backend (RFC 0011,
//! "Reaching manufakt.io's relay"; NXS-404): with the access token of its sign-in file as
//! `Authorization: Bearer`, as a device calls with its own (RFC 0001, "The backend's three
//! calls."). A 401 refreshes the access token once, through the session's serialized refresh, and
//! is tried again; a second 401, a refresh the broker refuses, no sign-in, or a sign-in of another
//! stage means the session must sign in again.

use std::sync::Arc;

use serde_json::Value;

use super::backend::{self, BackendError};
use super::session::SessionSignIn;
use super::tokens::{Bearer, CallError};
use super::{Host, Stage};

/// A session's sign-in to one stage, from its sign-in file.
pub struct SessionSigned {
    host: Arc<dyn Host>,
    stage: Stage,
    sign_in: SessionSignIn,
}

impl SessionSigned {
    /// The sign-in to `stage` that `sign_in` holds.
    pub fn new(host: Arc<dyn Host>, stage: Stage, sign_in: SessionSignIn) -> SessionSigned {
        SessionSigned {
            host,
            stage,
            sign_in,
        }
    }
}

impl Bearer for SessionSigned {
    fn stage(&self) -> &Stage {
        &self.stage
    }

    fn call(&self, method: &str, params: Option<Value>) -> Result<Value, CallError> {
        let access = self
            .sign_in
            .access_token_of(self.host.as_ref(), &self.stage.name)?;
        match backend::call(&self.stage, &access, method, params.clone()) {
            Err(BackendError::Status(401, _)) => {}
            other => return other.map_err(CallError::Backend),
        }
        let access = self
            .sign_in
            .refreshed(self.host.as_ref(), &self.stage.name, &access)?;
        match backend::call(&self.stage, &access, method, params) {
            Err(BackendError::Status(401, _)) => Err(CallError::SignInRequired(format!(
                "manufakt.io's backend answered 401 to {method} again after the session's sign-in was renewed"
            ))),
            other => other.map_err(CallError::Backend),
        }
    }
}

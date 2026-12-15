//! manufakt.io's backend (RFC 0001, "Sync", **The backend's three calls.**): JSON-RPC 2.0 at the
//! stage's endpoint, with the broker's access token as `Authorization: Bearer`. An error carries
//! the HTTP status as its code and the reason as its name.

use std::fmt;

use serde_json::{json, Value};

use super::Stage;

/// Why a call gave no result.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BackendError {
    /// The backend answered with an error: its HTTP status and its name.
    Status(u16, String),
    /// The backend could not be reached, or its answer could not be read.
    Unreachable(String),
}

impl fmt::Display for BackendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            BackendError::Status(code, name) => {
                write!(f, "manufakt.io's backend answered {code} {name}")
            }
            BackendError::Unreachable(e) => {
                write!(f, "manufakt.io's backend cannot be reached: {e}")
            }
        }
    }
}

/// Calls `method` with the arguments `args` at `stage`'s backend as the holder of `access`.
///
/// manufakt.io's backend (an @aws-blocks ApiNamespace) reads `params` as the positional argument
/// list, so `args` goes on the wire as the array `params` (NXS-506): the call
/// `relayApi.admission({identity})` is `"params":[{"identity":"<hex>"}]`. A call without
/// arguments sends no `params`.
pub fn call(
    stage: &Stage,
    access: &str,
    method: &str,
    args: &[Value],
) -> Result<Value, BackendError> {
    let mut request = json!({"jsonrpc": "2.0", "id": 1, "method": method});
    if !args.is_empty() {
        request["params"] = Value::Array(args.to_vec());
    }
    let answer: Value = match crate::http::client()
        .post(&stage.backend)
        .set("Authorization", &format!("Bearer {access}"))
        .set("Content-Type", "application/json")
        .send_string(&request.to_string())
    {
        Ok(response) => super::json(response).map_err(BackendError::Unreachable)?,
        Err(ureq::Error::Status(status, response)) => {
            let body: Value = super::json(response).unwrap_or_default();
            let name = body["error"]["message"]
                .as_str()
                .unwrap_or("error")
                .to_owned();
            return Err(BackendError::Status(status, name));
        }
        Err(e) => return Err(BackendError::Unreachable(e.to_string())),
    };
    if let Some(error) = answer.get("error") {
        let code = error["code"]
            .as_u64()
            .and_then(|c| u16::try_from(c).ok())
            .unwrap_or(500);
        let name = error["message"].as_str().unwrap_or("error").to_owned();
        return Err(BackendError::Status(code, name));
    }
    answer
        .get("result")
        .cloned()
        .ok_or_else(|| BackendError::Unreachable("an answer without a result".to_owned()))
}

//! The calls for the one page of a session that starts a project (NXS-607; RFC 0012, "The browser
//! package's calls for the one page"), as far as NoCentralDB's current pin carries them:
//!
//! ```ts
//! signSessionAccount(key: string, fields: { identity: string; member: string; code: string | null }): Promise<{ id: string; sig: string }>
//! ```

use js_sys::Promise;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use super::{field, js, rejected};
use crate::{other, sign_session_account};

#[wasm_bindgen(typescript_custom_section)]
const SESSION_TYPES: &str = r#"
/** What `signSessionAccount` signs (RFC 0012, "The account, signed for the session"). */
export interface SessionAccountFields {
  /** The identity of the account this browser is a device of: 64 hex digits. */
  identity: string;
  /** The session's member id, the link's `member`. */
  member: string;
  /** The device code's `user_code`, the link's `code`; null when the link carries none. */
  code: string | null;
}

/** What `signSessionAccount` resolves with, each base64url without padding. */
export interface SessionAccount {
  /** The id manufakt.io's backend keeps the signed identity under. */
  id: string;
  sig: string;
}
"#;

/// Signs the account `fields.identity` for the session under the link's `key`, 32 bytes in
/// base64url without padding, which the page sends nowhere: resolves with `{ id, sig }`, which
/// the page sends to its backend with the identity. A key that is not one rejects with `invalid`.
#[wasm_bindgen(js_name = signSessionAccount, unchecked_return_type = "Promise<SessionAccount>")]
pub fn sign_session_account_js(
    key: String,
    #[wasm_bindgen(unchecked_param_type = "SessionAccountFields")] fields: JsValue,
) -> Promise {
    future_to_promise(async move {
        let text = |name: &str| -> Result<String, JsValue> {
            field(&fields, name)?
                .as_string()
                .ok_or_else(|| rejected(other(&format!("{name} is no string"))))
        };
        let identity = text("identity")?;
        let member = text("member")?;
        let code = field(&fields, "code")?;
        let code = if code.is_null() || code.is_undefined() {
            None
        } else {
            Some(
                code.as_string()
                    .ok_or_else(|| rejected(other("code is no string")))?,
            )
        };
        let signed =
            sign_session_account(&key, &identity, &member, code.as_deref()).map_err(rejected)?;
        Ok(js(&signed))
    })
}

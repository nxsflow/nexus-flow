//! The recovery code of an account the browser created (NXS-572; RFC 0012, "When the browser
//! creates the account"):
//!
//! ```ts
//! engine.recoveryCode(): Promise<RecoveryCode | null>
//! code.words: string[]; code.challenge: [number, number]; code.confirm([word, word]): Promise<void>
//! ```
//!
//! A database `openPersistent` opened under a name not opened before created an account with its
//! account space, and with it the account's recovery code: `recoveryCode()` resolves with it
//! until the person confirmed it, then with `null`. A database `openForPairing` opened holds none,
//! and resolves with `null`. manufakt.io shows the code after the run, as for an account it
//! creates today: `words` are the twelve words, `challenge` the two positions, counted from 1,
//! whose words the person types back to `confirm`. When both match, the database forgets the code;
//! a word that does not match rejects with `invalid`, names its position and never a word, and the
//! database keeps the code, so the page asks again.
//!
//! The code holds the database open, so the engine keeps it and the page's object reaches it only
//! weakly: `close()` drops it with the database. After `close()`, `words` and `challenge` are
//! empty and `confirm` rejects with `other`.

use std::rc::{Rc, Weak};

use js_sys::{Array, Promise};
use nexus_flow_facade::RecoveryCode as Code;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use super::{closed, rejected, BrowserEngine};
use crate::{failure, other};

#[wasm_bindgen]
impl BrowserEngine {
    /// The recovery code of the account this database created, while the person has not
    /// confirmed they stored it; `null` after, and for a database opened for pairing.
    #[wasm_bindgen(js_name = recoveryCode, unchecked_return_type = "Promise<RecoveryCode | null>")]
    pub fn recovery_code(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let code = engine
                .recovery_code()
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(match code {
                Some(code) => {
                    let code = Rc::new(code);
                    let shown = Rc::downgrade(&code);
                    inner.codes.borrow_mut().push(code);
                    RecoveryCode { code: shown }.into()
                }
                None => JsValue::NULL,
            })
        })
    }
}

/// The account's recovery code, from `recoveryCode`, which the engine holds until `close()`.
#[wasm_bindgen]
pub struct RecoveryCode {
    code: Weak<Code>,
}

#[wasm_bindgen]
impl RecoveryCode {
    /// The twelve words, in order, for the person to write down or keep in a password manager;
    /// none after `close()`.
    #[wasm_bindgen(getter, unchecked_return_type = "string[]")]
    pub fn words(&self) -> Array {
        let Some(code) = self.code.upgrade() else {
            return Array::new();
        };
        code.words().iter().map(|w| JsValue::from_str(w)).collect()
    }

    /// The two positions, counted from 1 and in order, whose words the person types back to
    /// `confirm`. They stay the same for this code; the next `recoveryCode()` picks new ones. None
    /// after `close()`.
    #[wasm_bindgen(getter, unchecked_return_type = "[number, number]")]
    pub fn challenge(&self) -> Array {
        let Some(code) = self.code.upgrade() else {
            return Array::new();
        };
        code.challenge()
            .iter()
            .map(|p| JsValue::from(*p as u32))
            .collect()
    }

    /// Confirms that the person stored the code, with the two words typed back in the order of
    /// `challenge`; letter case and spacing do not matter. When both match, the database forgets
    /// the code, and `recoveryCode()` resolves with `null` from then on. A word that does not
    /// match rejects with `invalid`, and the database keeps the code.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn confirm(
        &self,
        #[wasm_bindgen(unchecked_param_type = "[string, string]")] words: Array,
    ) -> Promise {
        let code = self.code.clone();
        future_to_promise(async move {
            let code = code.upgrade().ok_or_else(closed)?;
            let typed: Vec<String> = words.iter().filter_map(|w| w.as_string()).collect();
            let [first, second] = typed.as_slice() else {
                return Err(rejected(other("confirm takes the two typed words")));
            };
            code.confirm([first, second])
                .await
                .map_err(|e| rejected(failure(&e.into())))?;
            Ok(JsValue::UNDEFINED)
        })
    }
}

//! The calls for the one page of a session that starts a project (NXS-607; RFC 0012, "The browser
//! package's calls for the one page"), as far as NoCentralDB's current pin carries them:
//!
//! ```ts
//! signSessionAccount(key: string, fields: { identity: string; member: string; code: string | null }): Promise<{ id: string; sig: string }>
//! engine.findRepositorySpaces(origin: { host, org, repo }): Promise<{ own: FoundSpace[]; others: FoundSpace[] }>
//! engine.createRepositorySpace(origin: { host, org, repo }): Promise<HeldSpace>
//! discardPairing(engine: BrowserEngine): Promise<void>
//! ```
//!
//! Both engine calls run on the browser's device database, a device of the person's account, and
//! check the link's repository first: parts that do not cut into an origin, or a loopback host,
//! reject with `origin-invalid`. `findRepositorySpaces` reads what the database holds, so the page
//! calls `sync()` first; each space it finds is a `HeldSpace` with `tickets`, how many it holds,
//! and `lastChange`, the ISO time of the ticket that changed last, or `null`. `createRepositorySpace`
//! creates nothing where the only spaces of that origin are another account's
//! (`space-of-other-account`). The space it creates reaches the relay at the next `sync`, whose
//! relay options give `admission`: without one, that sync rejects with `not-admitted`.
//! `discardPairing` ends a browser's own database that asked to be paired and was not: it
//! withdraws the engine's open request, closes the engine, and deletes the database with its keys,
//! so nothing is left behind. `addSession` and `pairingRequests` with a challenge are not here
//! yet: they wait for NoCentralDB to add an agent into spaces at its pairing (NXS-578).

use std::rc::Rc;

use js_sys::Promise;
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use nexus_flow_facade::Engine;
use wasm_bindgen_futures::JsFuture;

use super::{closed, field, js, rejected, BrowserEngine, Inner, RELAYS};
use crate::{
    create_repository_space, end_pairing, failure, find_repository_spaces, other,
    sign_session_account, Failure, PairingEnd,
};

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

/** A repository as a session's link names it, cut into its parts (RFC 0012, "The parts"). */
export interface Origin {
  host: string;
  org: string;
  repo: string;
}

/** What `findRepositorySpaces` resolves with, each list in the order of the ids. */
export interface FoundSpaces {
  /** The repository spaces of that origin the account created, where this browser's role is `owner` or `developer`. */
  own: FoundSpace[];
  /** Those of that origin another account created, a teammate's. */
  others: FoundSpace[];
}

/** A space `findRepositorySpaces` found: as `spaces()` lists it, with its tickets (MAN-145). */
export interface FoundSpace extends HeldSpace {
  /** The tickets the space holds, archived ones included. */
  tickets: number;
  /**
   * The ISO time of the ticket that changed last, after the page's sync; null for a space without
   * tickets. A change of a decision or a note alone does not move it.
   */
  lastChange: string | null;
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

/// The parts `{ host, org, repo }` of `origin`, each a string.
fn parts(origin: &JsValue) -> Result<(String, String, String), JsValue> {
    let text = |name: &str| -> Result<String, JsValue> {
        field(origin, name)?
            .as_string()
            .ok_or_else(|| rejected(other(&format!("{name} is no string"))))
    };
    Ok((text("host")?, text("org")?, text("repo")?))
}

#[wasm_bindgen]
impl BrowserEngine {
    /// The repository spaces of `origin` this database holds, compared by the origin's key: the
    /// account's own and another account's, each with its `tickets` and `lastChange`. It reads
    /// what the database holds, so the page syncs first. A repository that does not hold rejects
    /// with `origin-invalid`.
    #[wasm_bindgen(js_name = findRepositorySpaces, unchecked_return_type = "Promise<FoundSpaces>")]
    pub fn find_repository_spaces(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Origin")] origin: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let (host, org, repo) = parts(&origin)?;
            let relay = RELAYS.with(|r| r.borrow().get(&inner.id).map(|relay| relay.url.clone()));
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let found = find_repository_spaces(engine, &host, &org, &repo, relay.as_deref())
                .await
                .map_err(rejected)?;
            Ok(js(&found))
        })
    }

    /// Creates the repository space of `origin` under this database's account, with its kind
    /// marker, the origin, this browser's `owner` role record and the records of the account's
    /// other devices, and resolves with it as `spaces()` lists it. A repository that does not hold
    /// rejects with `origin-invalid`, and a database whose only spaces of that origin another
    /// account created with `space-of-other-account`; neither creates anything.
    #[wasm_bindgen(js_name = createRepositorySpace, unchecked_return_type = "Promise<HeldSpace>")]
    pub fn create_repository_space(
        &self,
        #[wasm_bindgen(unchecked_param_type = "Origin")] origin: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let (host, org, repo) = parts(&origin)?;
            let relay = RELAYS.with(|r| r.borrow().get(&inner.id).map(|relay| relay.url.clone()));
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let created = create_repository_space(engine, &host, &org, &repo, relay.as_deref())
                .await
                .map_err(rejected)?;
            Ok(js(&created))
        })
    }
}

/// Ends the browser's own database that asked to be paired and was not accepted (RFC 0012,
/// "manufakt.io's constraints for the page", point 3): withdraws the engine's open request, so the
/// account's devices stop showing it, closes the engine, and deletes the database with its keys.
/// It works in every state the request ended in: withdrawn, declined, lapsed or no longer waiting,
/// and on a database reopened while it waits, which holds no request. A database that is a device
/// of an account, paired or the account's own, is never deleted: it rejects with `not-allowed`,
/// and its engine stays open; so does one whose accept arrived while it was discarded, which is
/// then a device. One the relay could not withdraw rejects as `withdraw()` does, and nothing is
/// closed or deleted.
#[wasm_bindgen(js_name = discardPairing, unchecked_return_type = "Promise<void>")]
pub fn discard_pairing(engine: &BrowserEngine) -> Promise {
    let inner = Rc::clone(&engine.inner);
    future_to_promise(async move {
        match discard(&inner).await? {
            Some(PairingEnd::Device) => Err(rejected(Failure {
                kind: "not-allowed",
                message: "the database is a device of an account, which is never discarded"
                    .to_owned(),
                code: None,
            })),
            Some(PairingEnd::Discard) => Ok(JsValue::UNDEFINED),
            None => Err(closed()),
        }
    })
}

/// Ends the pairing of `inner`'s database as `discardPairing` has it: decides by [`end_pairing`],
/// and unless the database is a device, closes the engine and deletes the database. `None` when
/// the engine was closed or discarded already; the engine stays locked from the decision to the
/// close, so a second end that runs meanwhile finds it closed.
pub(super) async fn discard(inner: &Rc<Inner>) -> Result<Option<PairingEnd>, JsValue> {
    let request = inner.request.borrow().clone();
    {
        let mut guard = inner.engine.lock().await;
        let Some(engine) = guard.as_ref() else {
            return Ok(None);
        };
        let end = end_pairing(engine, request.as_deref())
            .await
            .map_err(rejected)?;
        if end == PairingEnd::Device {
            return Ok(Some(end));
        }
        guard.take();
    }
    drop(request);
    inner.request.borrow_mut().take();
    RELAYS.with(|r| r.borrow_mut().remove(&inner.id));
    inner.listeners.borrow_mut().clear();
    inner.codes.borrow_mut().clear();
    // Calls of the page still running on the request end at the next turns of the event loop,
    // and give the database back with it.
    for _ in 0..8 {
        let _ = JsFuture::from(Promise::resolve(&JsValue::UNDEFINED)).await;
    }
    if let Some(name) = &inner.name {
        Engine::delete_browser_database(name)
            .await
            .map_err(|e| rejected(failure(&e)))?;
    }
    Ok(Some(PairingEnd::Discard))
}

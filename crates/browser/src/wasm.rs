//! The bindings manufakt.io's worker calls (wasm32 only), as agreed with manufakt.io on
//! 2026-12-14 (NXS-398):
//!
//! ```ts
//! openInMemory(): Promise<BrowserEngine>
//! openPersistent(name: string): Promise<BrowserEngine>
//! openForPairing(name: string): Promise<BrowserEngine>
//! engine.invitation(): { invitation: string; fingerprint: string }
//! engine.identity(): Promise<string | null>
//! engine.waitForPairing({ identity, relayUrl, relayToken }): Promise<PairingWait>
//! wait.invitation: string; wait.until: string
//! wait.completed(): Promise<void>
//! wait.withdraw(): Promise<void>
//! engine.sync({ spaceId, relayUrl, relayToken: () => Promise<string>, onStatus?: (status) => void }): Promise<void>
//! engine.tickets(spaceId): Promise<{ projects: { id, key, title, tickets }[]; unassigned }>
//! engine.onChange((spaceId) => void): () => void
//! engine.spaces(): Promise<{ spaceId: string; relayUrl: string | null }[]>
//! engine.close(): Promise<void>
//! ```
//!
//! A promise rejects with `{ kind, message }`, `kind` one of `pairing-refused`, `relay`,
//! `storage-unavailable`, `storage-failed`, `storage-lost`, `not-allowed`, `pairing-expired`,
//! `pairing-declined`, `no-mailbox`, `invalid`, `invalid-certificate` or `other`
//! ([`crate::Failure`]).
//!
//! `openPersistent(name)` (NXS-522) opens the database `name` on OPFS, with its keys in
//! IndexedDB: after a reload the same name opens the same member, with the spaces and tickets it
//! holds, so the page syncs again without a new pairing. A name is 1 to 64 of `a`-`z`, `0`-`9`,
//! `-` and `_`. One tab of the origin at a time: while one worker holds the database, an open in
//! another tab rejects with `storage-failed`, and `close()` gives it back. A browser without OPFS
//! rejects with `storage-unavailable`, and a database whose files the browser dropped with
//! `storage-lost`; nothing falls back to memory.
//!
//! An engine reads one space: the first it syncs. `sync` waits for the membership to arrive,
//! then until the space is caught up; it takes the engine in short turns, so a `tickets` call
//! meanwhile answers from what the database holds. `relayToken` is called before each
//! connection; its token goes into the relay URL as `access_token`, and a token it fails to give
//! makes `sync` reject with `relay`.
//!
//! `onStatus`, when given, is called after each turn that ended with the space not caught up yet
//! (NXS-509), with what the sync still waits on: `{ spaceId, connection, error, held,
//! initialSyncComplete, behind, unconfirmed, lastError, errorTurns }` ([`crate::Status`]). An
//! error the SDK reports in several turns of the sync keeps `lastError` set and counts up
//! `errorTurns`, also across the turns between, which report no error while the SDK reconnects.
//! A callback that throws does not stop the sync.
//!
//! `openForPairing(name)` (NXS-535; RFC 0012, "What the browser package builds") opens the
//! database `name` on OPFS as `openPersistent` does, but for pairing: a name not opened before
//! draws a member key and holds no account, so `identity()` is `null` until a device of the
//! person's account paired it; one opened before keeps the account it was paired into. Its
//! invitation is there from the open. `waitForPairing({ identity, relayUrl, relayToken })` tells
//! the relay that the database waits for an answer from the account `identity`, 64 hex digits,
//! taking the relay as `sync` does, and resolves with the wait: `wait.invitation` is the
//! invitation to hand to the device that pairs it, `wait.until` when the relay lets it lapse (10
//! minutes after it took it), `wait.completed()` resolves once a device of the account paired the
//! database, and `wait.withdraw()` deletes the wait at the relay at once, after which
//! `completed()` rejects with `pairing-expired` and a new `waitForPairing` works right away. The
//! wait lives as long as the page: a second `waitForPairing` on the same database while one is
//! open rejects with `not-allowed`, also after a reload, until the old wait lapses at the relay.
//! `identity()` is the account's identity, 64 lowercase hex digits, the same on every device of
//! the account, or `null` while the database waits to be paired.
//!
//! `spaces()` lists the spaces the database holds that a page reads (NXS-522): those of
//! nexus-flow's model its member is a member of, without its own account space. `relayUrl` is the
//! relay URL the page last gave `sync`, without the token, or `null` before a sync: the database
//! syncs every space through that one relay.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Function, Promise, Reflect, JSON};
use nexus_flow_facade::{
    CaughtUpError, Engine, Error, Invited, RelayError, SpaceId, TicketError, TicketQuery,
};
use serde::Serialize;
use tokio::sync::Mutex;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{future_to_promise, JsFuture};

use nexus_flow_facade::RelayWait;

use crate::{board, failure, other, relay_url, spaces, Board, Failure, Held, Turns};

/// How long `sync` holds the engine in one turn before it lets a read in.
const TURN: Duration = Duration::from_millis(250);

/// The relay a `sync` named, by engine: its URL and the function that gives a token.
struct Relay {
    url: String,
    token: Function,
}

thread_local! {
    /// The relays of the open engines. The SDK's relay function must be `Send`, which a JS
    /// function is not, so it finds its relay here by the engine's number; a worker has one
    /// thread.
    static RELAYS: RefCell<HashMap<u32, Relay>> = RefCell::new(HashMap::new());
    static NEXT: Cell<u32> = const { Cell::new(0) };
}

/// The relay URL with a fresh token for the engine `id`.
async fn url_of(id: u32) -> Result<String, RelayError> {
    let relay = RELAYS.with(|r| {
        r.borrow()
            .get(&id)
            .map(|relay| (relay.url.clone(), relay.token.clone()))
    });
    let (url, token) = relay.ok_or(RelayError::Unavailable)?;
    let answer = token
        .call0(&JsValue::UNDEFINED)
        .map_err(|_| required("the page's token function threw"))?;
    let token = JsFuture::from(Promise::resolve(&answer))
        .await
        .map_err(|_| required("the page's token function was rejected"))?
        .as_string()
        .filter(|token| !token.is_empty())
        .ok_or_else(|| required("the page's token function gave no token"))?;
    Ok(relay_url(&url, &token))
}

/// The sign-in is gone, for `reason` (NXS-503).
fn required(reason: &str) -> RelayError {
    RelayError::SignInRequired(reason.to_owned())
}

fn js<T: Serialize>(value: &T) -> JsValue {
    match serde_json::to_string(value) {
        Ok(text) => JSON::parse(&text).unwrap_or(JsValue::NULL),
        Err(_) => JsValue::NULL,
    }
}

fn rejected(failure: Failure) -> JsValue {
    js(&failure)
}

fn closed() -> JsValue {
    rejected(other("the engine is closed"))
}

struct Inner {
    id: u32,
    engine: Mutex<Option<Engine>>,
    invited: Invited,
    /// The space this engine reads: the first it synced.
    space: RefCell<Option<SpaceId>>,
    /// The board the last sync read, to tell whether a sync changed it.
    shown: RefCell<Option<Board>>,
    listeners: RefCell<Vec<(u32, Function)>>,
    next_listener: Cell<u32>,
}

impl Inner {
    /// The board of the engine's space; empty before a sync caught up with it.
    async fn board(&self, space: SpaceId) -> Result<Board, JsValue> {
        let empty = Board {
            projects: Vec::new(),
            unassigned: Vec::new(),
        };
        match *self.space.borrow() {
            None => return Ok(empty),
            Some(read) if read != space => {
                return Err(rejected(other(
                    "this engine reads one space, the first it synced; open another engine for another space",
                )))
            }
            Some(_) => {}
        }
        let guard = self.engine.lock().await;
        let engine = guard.as_ref().ok_or_else(closed)?;
        match engine.tickets(TicketQuery::default()).await {
            Ok(page) => Ok(board(page.items)),
            Err(Error::Ticket(TicketError::NotHeld { .. })) => Ok(empty),
            Err(error) => Err(rejected(failure(&error))),
        }
    }

    /// The spaces the database holds, each with the relay the engine syncs through.
    async fn spaces(&self) -> Result<Vec<Held>, JsValue> {
        let guard = self.engine.lock().await;
        let engine = guard.as_ref().ok_or_else(closed)?;
        let held = engine.spaces().await.map_err(|e| rejected(failure(&e)))?;
        let relay = RELAYS.with(|r| r.borrow().get(&self.id).map(|relay| relay.url.clone()));
        Ok(spaces(&held, relay.as_deref()))
    }

    async fn sync(
        &self,
        space: SpaceId,
        relay: Relay,
        on_status: Option<Function>,
    ) -> Result<(), JsValue> {
        if let Some(read) = *self.space.borrow() {
            if read != space {
                return Err(rejected(other(
                    "this engine reads one space, the first it synced; open another engine for another space",
                )));
            }
        }
        RELAYS.with(|r| r.borrow_mut().insert(self.id, relay));
        let mut turns = Turns::default();
        loop {
            let mut guard = self.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            match engine.caught_up(space, Some(TURN)).await {
                Ok(()) => break,
                Err(Error::CaughtUp(CaughtUpError::TimedOut(behind))) => {
                    drop(guard);
                    let status = turns.turn(&behind);
                    if let Some(on_status) = &on_status {
                        let _ = on_status.call1(&JsValue::UNDEFINED, &js(&status));
                    }
                }
                Err(error) => return Err(rejected(failure(&error))),
            }
        }
        *self.space.borrow_mut() = Some(space);
        let now = self.board(space).await?;
        let changed = self.shown.borrow().as_ref() != Some(&now);
        if changed {
            *self.shown.borrow_mut() = Some(now);
            let listeners: Vec<Function> = self
                .listeners
                .borrow()
                .iter()
                .map(|(_, f)| f.clone())
                .collect();
            let id = JsValue::from_str(&space.to_string());
            for listener in listeners {
                let _ = listener.call1(&JsValue::UNDEFINED, &id);
            }
        }
        Ok(())
    }
}

#[wasm_bindgen(typescript_custom_section)]
const SYNC_TYPES: &str = r#"
/** What `sync` waits on after a turn the space is not caught up yet (NXS-509). */
export interface SyncStatus {
  /** The space the sync waits for; null when the report names none. */
  spaceId: string | null;
  /** The relay connection. */
  connection: "connected" | "connecting" | "offline" | "paused" | "none" | "unknown";
  /**
   * The SDK's sync error at the end of this turn, by its code; cleared on each new connection.
   * Some connections end without any code, such as one whose download of a large entry failed:
   * the connection then cycles with `error` null.
   */
  error: string | null;
  /** Whether the database holds any of the space yet: it does once the membership arrived. */
  held: boolean;
  /** Whether a pull reached the relay's head since the database opened. */
  initialSyncComplete: boolean;
  /** Relay positions of the space heard of but not folded yet. */
  behind: number;
  /** This member's changes the relay has not confirmed. */
  unconfirmed: number;
  /** The last error any turn of this sync reported, kept while later turns report none. */
  lastError: string | null;
  /** In how many turns of this sync `lastError` was reported. */
  errorTurns: number;
}

/** A space `spaces()` lists (NXS-522). */
export interface HeldSpace {
  spaceId: string;
  /** The relay URL the page last gave `sync`, without the token; null before a sync. */
  relayUrl: string | null;
}

/** The options of `waitForPairing` (NXS-535). */
export interface WaitForPairingOptions {
  /** The identity of the account whose device pairs this database: 64 hex digits. */
  identity: string;
  relayUrl: string;
  /** Called before each connection; its token goes into the relay URL as `access_token`. */
  relayToken: () => Promise<string>;
}

/** The options of `sync`. */
export interface SyncOptions {
  spaceId: string;
  relayUrl: string;
  /** Called before each connection; its token goes into the relay URL as `access_token`. */
  relayToken: () => Promise<string>;
  /** Called after each turn the space is not caught up yet, with what the sync waits on. */
  onStatus?: (status: SyncStatus) => void;
}
"#;

/// A member database, in memory or on OPFS, open in this worker.
#[wasm_bindgen]
pub struct BrowserEngine {
    inner: Rc<Inner>,
}

/// The number of the next engine this worker opens.
fn next_id() -> u32 {
    NEXT.with(|n| {
        let id = n.get();
        n.set(id.wrapping_add(1));
        id
    })
}

/// The binding of the engine `engine`, opened as number `id`.
async fn bound(id: u32, engine: Engine) -> BrowserEngine {
    let invited = engine.invitation().await;
    BrowserEngine {
        inner: Rc::new(Inner {
            id,
            engine: Mutex::new(Some(engine)),
            invited,
            space: RefCell::new(None),
            shown: RefCell::new(None),
            listeners: RefCell::new(Vec::new()),
            next_listener: Cell::new(0),
        }),
    }
}

/// Opens a member database in memory with a fresh identity, whose keys stay in memory only.
#[wasm_bindgen(js_name = openInMemory)]
pub async fn open_in_memory() -> Result<BrowserEngine, JsValue> {
    let id = next_id();
    let engine = Engine::open_in_memory(move || url_of(id))
        .await
        .map_err(|e| rejected(failure(&e)))?;
    Ok(bound(id, engine).await)
}

/// Opens the member database `name` in this browser (NXS-522): on OPFS, with its keys in
/// IndexedDB, so a reload opens the same member with the spaces and tickets it holds, and needs
/// no new pairing; a name not opened before is a new database with a fresh identity. One tab of
/// the origin at a time. Rejects with `storage-unavailable`, `storage-failed` or `storage-lost`,
/// and never falls back to memory.
#[wasm_bindgen(js_name = openPersistent)]
pub async fn open_persistent(name: String) -> Result<BrowserEngine, JsValue> {
    let id = next_id();
    let engine = Engine::open_browser(&name, move || url_of(id))
        .await
        .map_err(|e| rejected(failure(&e)))?;
    Ok(bound(id, engine).await)
}

/// Opens the database `name` in this browser for pairing (NXS-535): on OPFS, with its keys in
/// IndexedDB, as `openPersistent` does; a name not opened before draws a member key and holds no
/// account until a device of the person's account paired it. One tab of the origin at a time.
#[wasm_bindgen(js_name = openForPairing)]
pub async fn open_for_pairing(name: String) -> Result<BrowserEngine, JsValue> {
    let id = next_id();
    let engine = Engine::open_browser_for_pairing(&name, move || url_of(id))
        .await
        .map_err(|e| rejected(failure(&e)))?;
    Ok(bound(id, engine).await)
}

fn field(options: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    Reflect::get(options, &JsValue::from_str(name))
        .map_err(|_| rejected(other(&format!("the options need {name}"))))
}

/// The relay the options `options` name, as `sync` and `waitForPairing` take it: `relayUrl` and
/// the function `relayToken` that gives a token before each connection.
fn relay_of(options: &JsValue) -> Result<Relay, JsValue> {
    let url = field(options, "relayUrl")?
        .as_string()
        .ok_or_else(|| rejected(other("relayUrl is no string")))?;
    let token: Function = field(options, "relayToken")?
        .dyn_into()
        .map_err(|_| rejected(other("relayToken is no function")))?;
    Ok(Relay { url, token })
}

fn space_id(text: Option<String>) -> Result<SpaceId, JsValue> {
    text.and_then(|t| t.parse().ok())
        .ok_or_else(|| rejected(other("spaceId is no space id")))
}

#[wasm_bindgen]
impl BrowserEngine {
    /// `{ invitation, fingerprint }`, for `nxs member add <invitation> --role app --fingerprint
    /// <fingerprint>` on the person's device.
    pub fn invitation(&self) -> JsValue {
        #[derive(Serialize)]
        struct Shown<'a> {
            invitation: &'a str,
            fingerprint: &'a str,
        }
        js(&Shown {
            invitation: &self.inner.invited.invitation,
            fingerprint: &self.inner.invited.fingerprint,
        })
    }

    /// One sync of the space `spaceId` through the relay `relayUrl`, with a token from
    /// `relayToken()` per connection: resolves once the membership arrived and the space is
    /// caught up. `onStatus(status)`, when given, is called after each turn the space is not
    /// caught up yet, with what the sync waits on.
    pub fn sync(
        &self,
        #[wasm_bindgen(unchecked_param_type = "SyncOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(field(&options, "spaceId")?.as_string())?;
            let relay = relay_of(&options)?;
            let on_status = match field(&options, "onStatus")? {
                status if status.is_undefined() || status.is_null() => None,
                status => Some(
                    status
                        .dyn_into::<Function>()
                        .map_err(|_| rejected(other("onStatus is no function")))?,
                ),
            };
            inner.sync(space, relay, on_status).await?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// The tickets of the space `spaceId`: `{ projects: [{ id, key, title, tickets }],
    /// unassigned }`; empty before a sync caught up with it.
    pub fn tickets(&self, space: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            Ok(js(&inner.board(space).await?))
        })
    }

    /// The spaces the database holds that a page reads: `[{ spaceId, relayUrl }]`, in the order
    /// of their ids, without the member's own account space. `relayUrl` is the relay URL the page
    /// last gave `sync`, without the token; `null` before a sync.
    #[wasm_bindgen(unchecked_return_type = "Promise<HeldSpace[]>")]
    pub fn spaces(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move { Ok(js(&inner.spaces().await?)) })
    }

    /// Calls `listener(spaceId)` after each sync that changed what `tickets()` answers; returns
    /// the function that unsubscribes it.
    #[wasm_bindgen(js_name = onChange)]
    pub fn on_change(&self, listener: Function) -> Function {
        let id = self.inner.next_listener.get();
        self.inner.next_listener.set(id.wrapping_add(1));
        self.inner.listeners.borrow_mut().push((id, listener));
        let inner = Rc::downgrade(&self.inner);
        let unsubscribe = Closure::<dyn FnMut()>::new(move || {
            if let Some(inner) = inner.upgrade() {
                inner.listeners.borrow_mut().retain(|(l, _)| *l != id);
            }
        });
        unsubscribe.into_js_value().unchecked_into()
    }

    /// The identity of the account this database is a device of, 64 lowercase hex digits, the
    /// same on every device of the account; `null` while a database opened for pairing waits to
    /// be paired (NXS-535).
    #[wasm_bindgen(unchecked_return_type = "Promise<string | null>")]
    pub fn identity(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            Ok(match engine.account_identity() {
                Some(identity) => JsValue::from_str(&identity),
                None => JsValue::NULL,
            })
        })
    }

    /// Tells the relay `relayUrl` that this database, opened for pairing, waits for an answer
    /// from the account `identity`, with a token from `relayToken()` per connection, as `sync`
    /// takes them (NXS-535); resolves with the wait. A second wait while one is open rejects with
    /// `not-allowed`, an identity that is not 64 hex digits with `invalid`, and a relay that
    /// holds no mailbox for the account with `no-mailbox`.
    #[wasm_bindgen(js_name = waitForPairing, unchecked_return_type = "Promise<PairingWait>")]
    pub fn wait_for_pairing(
        &self,
        #[wasm_bindgen(unchecked_param_type = "WaitForPairingOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let identity = field(&options, "identity")?
                .as_string()
                .ok_or_else(|| rejected(other("identity is no string")))?;
            let relay = relay_of(&options)?;
            RELAYS.with(|r| r.borrow_mut().insert(inner.id, relay));
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let wait = engine
                .wait_for_pairing(&identity)
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(PairingWait {
                invitation: inner.invited.invitation.clone(),
                wait: Rc::new(wait),
            }
            .into())
        })
    }

    /// Closes the database. One in memory takes its keys and data with it; a persistent one keeps
    /// them, and its storage is free for the next open.
    pub fn close(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            inner.engine.lock().await.take();
            RELAYS.with(|r| r.borrow_mut().remove(&inner.id));
            inner.listeners.borrow_mut().clear();
            Ok(JsValue::UNDEFINED)
        })
    }
}

/// A database's open wait for an answer from an account, from `waitForPairing` (NXS-535).
#[wasm_bindgen]
pub struct PairingWait {
    invitation: String,
    wait: Rc<RelayWait>,
}

#[wasm_bindgen]
impl PairingWait {
    /// The invitation of the waiting database, to hand to the device of the account that pairs
    /// it: the same as `engine.invitation().invitation`.
    #[wasm_bindgen(getter)]
    pub fn invitation(&self) -> String {
        self.invitation.clone()
    }

    /// When the relay lets the wait lapse, in RFC 3339: 10 minutes after it took it.
    #[wasm_bindgen(getter)]
    pub fn until(&self) -> String {
        self.wait.until().to_owned()
    }

    /// Resolves once a device of the account paired the database, which is then a device of that
    /// account; rejects with `pairing-expired` once the wait lapsed or was withdrawn.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn completed(&self) -> Promise {
        let wait = Rc::clone(&self.wait);
        future_to_promise(async move {
            wait.completed()
                .await
                .map_err(|e| rejected(failure(&e.into())))?;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// Deletes the wait at the relay at once: `completed()` rejects with `pairing-expired`, and a
    /// new `waitForPairing` on the database works right away. A wait no longer open rejects with
    /// `pairing-expired`.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn withdraw(&self) -> Promise {
        let wait = Rc::clone(&self.wait);
        future_to_promise(async move {
            wait.withdraw()
                .await
                .map_err(|e| rejected(failure(&e.into())))?;
            Ok(JsValue::UNDEFINED)
        })
    }
}

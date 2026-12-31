//! The pairing bindings (NXS-535; RFC 0012, "What the browser package builds"):
//!
//! ```ts
//! engine.identity(): Promise<string | null>
//! engine.waitForPairing({ identity, relayUrl, relayToken }): Promise<PairingWait>
//! wait.invitation: string; wait.until: string; wait.completed(): Promise<void>; wait.withdraw(): Promise<void>
//! engine.pairThroughRelay({ invitation, relayUrl, relayToken }): Promise<string>
//! engine.requestPairing({ identity, relayUrl, relayToken }): Promise<PairingRequest>
//! request.until: string; request.challenged(): Promise<{ positions, words }>;
//! request.completed(): Promise<void>; request.withdraw(): Promise<void>
//! engine.pairingRequests({ relayUrl, relayToken }): Promise<PairingRequests>
//! requests.open(): Promise<IncomingPairingRequest[]>; requests.close(): void
//! incoming.kind, memberId, postedAt, until;
//! incoming.challenge(): Promise<{ positions: [number, number] }>;
//! incoming.accept([word, word], { spaces?: [{ space, role }] }?): Promise<{ added: string[] }>;
//! incoming.decline(): Promise<void>
//! engine.addSession(request, [word, word], { spaceId, role: "pm", sessionName, coordination? }):
//!   Promise<{ memberId: string; spaces: string[] }>
//! engine.fingerprintWords(): Promise<string[] | null>
//! engine.fingerprintWordsMatch([{ position, word }]): Promise<boolean>
//! ```
//!
//! A request by two typed words goes as NoCentralDB 0.7 has it (NXS-578): a device of the account
//! challenges it, which draws two positions; the requesting page shows its two words at them
//! (`challenged()`), and the person types them into the device that challenged, which accepts with
//! them. Those calls reject with `{ kind, message }`, and a wrong word with `position` and
//! `triesLeft` too (RFC 0012, "manufakt.io's constraints for the page", point 4). An agent's
//! request, a pm session's, is accepted into the spaces the page names, each with its NoCentralDB
//! role, on the same click (`accept(answers, { spaces })`; RFC 0012, "A cloud session starts a
//! project"; NoCentralDB NOC-1004); a device's request is accepted without them.
//!
//! Each call that reaches the relay takes it as `sync` does: `relayUrl`, and `relayToken`, called
//! before each connection. The browser writes no `spaceMember` record when a device pairs: `nxs`
//! writes its own, as the device that pairs or is paired. It writes a pm session's records, as the
//! member that adds it, in `addSession`.
//!
//! `pairThroughRelay`, `accept` and `addSession` resolve once the relay confirmed what the pairing
//! wrote, or after at most 30 seconds (NXS-686): the new member gets the account's spaces, and a
//! session its records, only from the relay, so a page that closes or drops a database in memory
//! before then leaves it without them. The pairing has happened either way, so a wait that ends
//! first is no rejection: the page reads `syncState().unconfirmed`, and while it is above 0 keeps
//! the database open, syncing, until it is 0. Changes the relay refused stay on this device, as
//! they do after a `sync`.

use std::cell::RefCell;
use std::rc::{Rc, Weak};

use js_sys::{Array, Promise};
use nexus_flow_facade::{
    AccountPairingRequest, AccountPairingWait, AccountRequest, AccountRequestsFollowing,
};
use wasm_bindgen::prelude::*;
use wasm_bindgen_futures::future_to_promise;

use super::{closed, field, rejected, relay_of, BrowserEngine, Inner, RELAYS};
use crate::{
    accept_spaces, add_session, ended_unaccepted, failure, other, rejection, typed_words, Failure,
    PairingEnd,
};

#[wasm_bindgen(typescript_custom_section)]
const PAIRING_TYPES: &str = r#"
/** The relay a pairing call reaches, as `sync` takes it (NXS-535). */
export interface PairingRelay {
  relayUrl: string;
  /** Called before each connection; its token goes into the relay URL as `access_token`. */
  relayToken: () => Promise<string>;
  /** Gives an admission for the account's identity, as `sync` takes it (NXS-607). */
  admission?: (identity: string) => Promise<string>;
}

/** What a requesting page shows once a device of the account challenged its request (NXS-578). */
export interface PairingChallenge {
  /** The two positions the device drew, counted from 1, in increasing order. */
  positions: [number, number];
  /** This database's words at the two positions, in their order: the only words the page shows. */
  words: [string, string];
}

/** A space an agent's accept adds it to, with its NoCentralDB role; `writer` when none is named (NOC-1004). */
export interface PairingSpace {
  /** The space's id, as `findRepositorySpaces` and `createRepositorySpace` give it. */
  space: string;
  role?: "reader" | "writer" | "admin";
}

/** The options of `IncomingPairingRequest.accept`: the spaces an agent joins on the accept. */
export interface PairingAcceptOptions {
  spaces?: PairingSpace[];
}

/** The options of `addSession` (RFC 0012): the repository space the pm session joins as admin. */
export interface AddSessionOptions {
  spaceId: string;
  role: "pm";
  /** The name the session's sign-in showed, written into its role records as `sessionName`. */
  sessionName: string;
  /**
   * The repository's coordination space, the one whose `repositories()` lists the repository
   * with `spaceId` as its `space` (NXS-659):
   * the same accept adds the session there as writer, with its `pm` role record and the same tag
   * as in the repository space, and to the coordination's factory space as reader, so pm posts to
   * the owner's board with no step in a terminal. A space that is no coordination space rejects
   * with `not-a-coordination-space` and the code `not_a_coordination_space`, and leaves the
   * request open. Without it, the session joins no coordination.
   */
  coordination?: string;
}

/** The options of `waitForPairing` and `requestPairing`. */
export interface PairingOptions extends PairingRelay {
  /** The identity of the account that pairs this database: 64 hex digits. */
  identity: string;
}

/** A word of an account fingerprint, typed at its position, counted from 1 (NXS-540). */
export interface FingerprintWord {
  position: number;
  word: string;
}

/** The options of `pairThroughRelay`. */
export interface PairThroughRelayOptions extends PairingRelay {
  /** The invitation of the device that waits for this account's answer. */
  invitation: string;
}
"#;

/// A string field of `options`.
fn text(options: &JsValue, name: &str) -> Result<String, JsValue> {
    field(options, name)?
        .as_string()
        .ok_or_else(|| rejected(other(&format!("{name} is no string"))))
}

impl Inner {
    /// Takes the relay of `options` for this engine's next connections.
    fn take_relay(&self, options: &JsValue) -> Result<(), JsValue> {
        let relay = relay_of(options)?;
        RELAYS.with(|r| r.borrow_mut().insert(self.id, relay));
        Ok(())
    }
}

#[wasm_bindgen]
impl BrowserEngine {
    /// The identity of the account this database is a device of, 64 lowercase hex digits, the
    /// same on every device of the account; `null` while a database opened for pairing waits to
    /// be paired.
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

    /// The fingerprint of this database's account as its 32 words, in order (NXS-540); `null`
    /// while a database opened for pairing waits to be paired.
    #[wasm_bindgen(js_name = fingerprintWords, unchecked_return_type = "Promise<string[] | null>")]
    pub fn fingerprint_words(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            Ok(match engine.account_fingerprint_words() {
                Some(words) => words
                    .iter()
                    .map(|w| JsValue::from_str(w))
                    .collect::<Array>()
                    .into(),
                None => JsValue::NULL,
            })
        })
    }

    /// Whether every word is this database's account fingerprint word at its position, counted
    /// from 1, ignoring case and the spaces around it: the check on the device the person already
    /// uses, after another device paired into the account (NXS-540). The positions come from the
    /// other device, drawn at random for this check. Resolves with `false` while the database
    /// holds no account. Fewer than three words, a position given twice, one outside 1 to 32, or
    /// anything but a list of `{ position, word }` rejects with `invalid`; the answer never says
    /// which word did not match.
    #[wasm_bindgen(js_name = fingerprintWordsMatch, unchecked_return_type = "Promise<boolean>")]
    pub fn fingerprint_words_match(
        &self,
        #[wasm_bindgen(unchecked_param_type = "FingerprintWord[]")] words: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let text = js_sys::JSON::stringify(&words)
                .ok()
                .and_then(|t| t.as_string())
                .unwrap_or_default();
            let value: serde_json::Value =
                serde_json::from_str(&text).unwrap_or(serde_json::Value::Null);
            let typed = typed_words(&value).map_err(rejected)?;
            let typed: Vec<(usize, &str)> = typed.iter().map(|(p, w)| (*p, w.as_str())).collect();
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let matched = engine
                .account_fingerprint_words_match(&typed)
                .map_err(|e| rejected(failure(&e)))?;
            Ok(JsValue::from_bool(matched))
        })
    }

    /// Tells the relay that this database, opened for pairing, waits for an answer from the
    /// account `identity`; resolves with the wait. A second wait or request while one is open
    /// rejects with `not-allowed`, an identity that is not 64 hex digits with `invalid`, and a
    /// relay that holds no mailbox for the account with `no-mailbox`.
    #[wasm_bindgen(js_name = waitForPairing, unchecked_return_type = "Promise<PairingWait>")]
    pub fn wait_for_pairing(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PairingOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let identity = text(&options, "identity")?;
            inner.take_relay(&options)?;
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

    /// Pairs the device whose invitation is `invitation`, which waits for an answer from this
    /// database's account, and sends it the answer through the relay; resolves with its member
    /// id, 64 hex digits. It works on the account's own database, the one `openPersistent` opens. NoCentralDB adds it as admin wherever this device is admin. A device
    /// that no longer waits rejects with `pairing-expired`, a text that is no invitation with
    /// `invalid`, and a database that holds no account key with `not-allowed`. It resolves once
    /// the relay confirmed the pairing's changes, or after at most 30 seconds without a rejection;
    /// `syncState().unconfirmed` then says whether some still wait (NXS-686).
    #[wasm_bindgen(js_name = pairThroughRelay, unchecked_return_type = "Promise<string>")]
    pub fn pair_through_relay(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PairThroughRelayOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let invitation = text(&options, "invitation")?;
            inner.take_relay(&options)?;
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let member = engine
                .pair_through_relay(&invitation)
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(JsValue::from_str(&member))
        })
    }

    /// Asks the account `identity` to pair this database, opened for pairing, by two typed
    /// words: resolves with the request, whose `challenged()` gives the two words the page shows
    /// once a device of the account challenged it. It rejects as `waitForPairing` does.
    #[wasm_bindgen(js_name = requestPairing, unchecked_return_type = "Promise<PairingRequest>")]
    pub fn request_pairing(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PairingOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let identity = text(&options, "identity")?;
            inner.take_relay(&options)?;
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let request = engine
                .request_account_pairing(&identity)
                .await
                .map_err(|e| rejected(failure(&e)))?;
            let request = Rc::new(request);
            let weak = Rc::downgrade(&request);
            inner.request.borrow_mut().replace(request);
            Ok(PairingRequest {
                request: weak,
                inner: Rc::downgrade(&inner),
            }
            .into())
        })
    }

    /// Follows this database's account's pairing mailbox until `close()`: resolves with the
    /// handle whose `open()` lists the requests that arrived. A database that holds no account
    /// key, such as one waiting to be paired, rejects with `not-allowed`.
    /// Adds the pm session of `request`, which this engine challenged, on the accept with the two
    /// typed `answers` (RFC 0012, "The browser package's calls for the one page"; NoCentralDB
    /// NOC-1004): to `options.spaceId` as admin and to pm's ad-hoc space as reader, which it takes
    /// from an earlier request that did not complete or creates, and then writes the session's `pm`
    /// role record in both, with `added` and `sessionName`. Resolves with the session's member id
    /// and the spaces it joined, the repository space first, then the ad-hoc space and the
    /// repository's factory space, then with `options.coordination` the coordination and its
    /// factory space (NXS-659). A wrong word rejects with `wrong-word`, its `position` and
    /// `triesLeft`, and leaves the request open; options that are not
    /// `{ spaceId, role: "pm", sessionName, coordination? }` reject as `invalid`, and a
    /// coordination that is no coordination space with `not-a-coordination-space` and its `code`.
    #[wasm_bindgen(
        js_name = addSession,
        unchecked_return_type = "Promise<{ memberId: string; spaces: string[] }>"
    )]
    pub fn add_session(
        &self,
        request: &IncomingPairingRequest,
        #[wasm_bindgen(unchecked_param_type = "[string, string]")] answers: Array,
        #[wasm_bindgen(unchecked_param_type = "AddSessionOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        let request = Rc::clone(&request.request);
        future_to_promise(async move {
            let typed: Vec<String> = answers.iter().filter_map(|w| w.as_string()).collect();
            let [first, second] = typed.as_slice() else {
                return Err(rejected(other("addSession takes the two typed words")));
            };
            let options: serde_json::Value = js_sys::JSON::stringify(&options)
                .ok()
                .and_then(|t| t.as_string())
                .and_then(|t| serde_json::from_str(&t).ok())
                .unwrap_or(serde_json::Value::Null);
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let added = add_session(engine, &request, [first, second], &options)
                .await
                .map_err(|rejection| super::js(&rejection))?;
            Ok(super::js(&added))
        })
    }

    #[wasm_bindgen(js_name = pairingRequests, unchecked_return_type = "Promise<PairingRequests>")]
    pub fn pairing_requests(
        &self,
        #[wasm_bindgen(unchecked_param_type = "PairingRelay")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            inner.take_relay(&options)?;
            let following = {
                let guard = inner.engine.lock().await;
                let engine = guard.as_ref().ok_or_else(closed)?;
                engine
                    .follow_account_requests()
                    .await
                    .map_err(|e| rejected(failure(&e)))?
            };
            Ok(PairingRequests {
                inner: Rc::clone(&inner),
                following: RefCell::new(Some(following)),
            }
            .into())
        })
    }
}

/// A database's open wait for an answer from an account, from `waitForPairing`.
#[wasm_bindgen]
pub struct PairingWait {
    invitation: String,
    wait: Rc<AccountPairingWait>,
}

#[wasm_bindgen]
impl PairingWait {
    /// The invitation of the waiting database, to hand to the device of the account that pairs
    /// it: the same as `engine.invitation().invitation`.
    #[wasm_bindgen(getter)]
    pub fn invitation(&self) -> String {
        self.invitation.clone()
    }

    /// When the relay lets the wait lapse: 10 minutes after it took it.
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

/// A database's open request to an account, by two typed words, from `requestPairing`. It reaches
/// the request and its engine only weakly: the engine holds the request, so `close()` and
/// `discardPairing` end it with the database, and its calls then reject with `other`.
///
/// A request that ends unaccepted leaves nothing behind (RFC 0012, "manufakt.io's constraints for
/// the page", point 3): once `withdraw()` withdrew it, or `completed()` rejects because it was
/// declined, lapsed, withdrawn or waits no more, the package closes the engine and deletes the
/// database with its keys, as `discardPairing` does. A page that asks again opens a new database
/// with `openForPairing`.
#[wasm_bindgen]
pub struct PairingRequest {
    request: Weak<AccountPairingRequest>,
    inner: Weak<Inner>,
}

#[wasm_bindgen]
impl PairingRequest {
    /// When the relay lets the request lapse: 10 minutes after it took it, an RFC 3339 time, by
    /// which the page shows the time left.
    #[wasm_bindgen(getter)]
    pub fn until(&self) -> String {
        self.request
            .upgrade()
            .map(|r| r.until().to_owned())
            .unwrap_or_default()
    }

    /// Resolves once a device of the account challenged the request, with the two positions it
    /// drew and this database's words at them, which the page shows for the person to type into
    /// that device. A request that closes unchallenged rejects as `completed()` does.
    #[wasm_bindgen(unchecked_return_type = "Promise<PairingChallenge>")]
    pub fn challenged(&self) -> Promise {
        let request = self.request.upgrade();
        future_to_promise(async move {
            let request = request.ok_or_else(closed)?;
            let challenge = request.challenged().await.map_err(|e| refused(e.into()))?;
            Ok(super::js(&serde_json::json!({
                "positions": challenge.positions,
                "words": challenge.words,
            })))
        })
    }

    /// Resolves once a device of the account accepted, and the database is a device of that
    /// account; rejects with `pairing-declined` when it was declined, `pairing-withdrawn` once
    /// `withdraw()` ended it, `pairing-lapsed` past `until`, `pairing-answered` when a device of
    /// the account answered it and no accept reached this one, and `pairing-not-waiting` when it
    /// ended otherwise. Before it rejects with one of these, it closes the engine and deletes the
    /// database, so the page offers "Ask again" with a new `openForPairing`.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn completed(&self) -> Promise {
        let request = self.request.upgrade();
        let inner = self.inner.clone();
        future_to_promise(async move {
            let request = request.ok_or_else(closed)?;
            let ended = request.completed().await;
            drop(request);
            match ended {
                Ok(()) => Ok(JsValue::UNDEFINED),
                Err(e) => {
                    let error: nexus_flow_facade::Error = e.into();
                    if ended_unaccepted(&error) {
                        if let Some(inner) = inner.upgrade() {
                            // The page learns why the request ended; a database that could not be
                            // deleted now is deleted at the next load.
                            let _ = super::session::discard(&inner).await;
                        }
                    }
                    Err(refused(error))
                }
            }
        })
    }

    /// Withdraws the request at the relay, so the account's devices stop showing it and
    /// `completed()` rejects with `pairing-withdrawn`, then closes the engine and deletes the
    /// database, as `discardPairing` does: the call for the page's `pagehide`. A request whose
    /// database was discarded already resolves; one a device accepted meanwhile rejects with
    /// `not-allowed`, and its database stays a device of the account.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn withdraw(&self) -> Promise {
        let inner = self.inner.upgrade();
        future_to_promise(async move {
            let Some(inner) = inner else {
                return Ok(JsValue::UNDEFINED);
            };
            match super::session::discard(&inner).await? {
                Some(PairingEnd::Device) => Err(rejected(Failure {
                    kind: "not-allowed",
                    message: "a device of the account accepted the request".to_owned(),
                    code: None,
                })),
                Some(PairingEnd::Discard) | None => Ok(JsValue::UNDEFINED),
            }
        })
    }
}

/// What a call on a request by two typed words rejects with: `{ kind, message }`, and a wrong
/// word's `position` and `triesLeft`.
fn refused(error: nexus_flow_facade::Error) -> JsValue {
    super::js(&rejection(&error))
}

/// The account's pairing mailbox, followed until `close()`, from `pairingRequests`.
#[wasm_bindgen]
pub struct PairingRequests {
    inner: Rc<Inner>,
    following: RefCell<Option<AccountRequestsFollowing>>,
}

#[wasm_bindgen]
impl PairingRequests {
    /// The open requests that arrived, oldest first; a request another device challenged leaves
    /// the list. A request is accepted through the object that challenged it.
    #[wasm_bindgen(unchecked_return_type = "Promise<IncomingPairingRequest[]>")]
    pub fn open(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        let following = self.following.borrow().is_some();
        future_to_promise(async move {
            if !following {
                return Err(rejected(other("the pairing requests are closed")));
            }
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let open = engine
                .account_requests()
                .map_err(|e| rejected(failure(&e)))?;
            Ok(open
                .into_iter()
                .map(|request| {
                    JsValue::from(IncomingPairingRequest {
                        inner: Rc::clone(&inner),
                        request: Rc::new(request),
                    })
                })
                .collect::<Array>()
                .into())
        })
    }

    /// Stops following the mailbox.
    pub fn close(&self) {
        self.following.borrow_mut().take();
    }
}

/// One open pairing request, as a device of the account shows it.
#[wasm_bindgen]
pub struct IncomingPairingRequest {
    inner: Rc<Inner>,
    request: Rc<AccountRequest>,
}

#[wasm_bindgen]
impl IncomingPairingRequest {
    /// `device` for a new device of the person, `agent` for a pm session.
    #[wasm_bindgen(getter)]
    pub fn kind(&self) -> String {
        self.request.kind().to_owned()
    }

    /// The requesting member's id, 64 hex digits, by which a page picks the request it was sent
    /// for, such as a session's from its link.
    #[wasm_bindgen(getter, js_name = memberId)]
    pub fn member_id(&self) -> String {
        self.request.member().to_owned()
    }

    /// When the relay took the request.
    #[wasm_bindgen(getter, js_name = postedAt)]
    pub fn posted_at(&self) -> String {
        self.request.posted_at().to_owned()
    }

    /// When the request lapses.
    #[wasm_bindgen(getter)]
    pub fn until(&self) -> String {
        self.request.until().to_owned()
    }

    /// Challenges the request: draws two positions, counted from 1 and in increasing order,
    /// whose words the requesting side then shows, and resolves with them once the relay took
    /// them. Only this object may then answer it. A request with positions already, another
    /// device's or this one's, or no longer open rejects with `pairing-not-waiting`, one past
    /// `until` with `pairing-lapsed`.
    #[wasm_bindgen(unchecked_return_type = "Promise<{ positions: [number, number] }>")]
    pub fn challenge(&self) -> Promise {
        let request = Rc::clone(&self.request);
        future_to_promise(async move {
            let positions = request.challenge().await.map_err(|e| refused(e.into()))?;
            Ok(super::js(&serde_json::json!({ "positions": positions })))
        })
    }

    /// Accepts the request with the two words the person typed from the requesting side's
    /// screen, in its order, and pairs the requesting member into the account. A word that does
    /// not match rejects with `wrong-word`, its `position` and `triesLeft`, and leaves the request
    /// open; the third pair that does not match declines it (`pairing-declined`). Before this
    /// object's `challenge()` it rejects with `pairing-not-waiting`.
    ///
    /// For an agent's request, `options.spaces` names the spaces it joins on the same accept, each
    /// with its role: once the relay took the answer the agent is added to each, and `added` lists
    /// them (NoCentralDB NOC-1004). A space this device does not administer rejects with
    /// `not-allowed`, one it does not hold, the account space, one named twice, or any space for a
    /// device's request with `invalid`; the request then stays open, and nothing is added or
    /// answered. Without spaces it accepts as before; for a device `added` lists the spaces
    /// NoCentralDB added it to, those where this device is an admin. A device's request is
    /// accepted once this database caught up on the account's spaces, so the new device joins
    /// every one of them (NXS-630); one that does not catch up within a minute rejects with
    /// `relay`, and the request stays open.
    #[wasm_bindgen(unchecked_return_type = "Promise<{ added: string[] }>")]
    pub fn accept(
        &self,
        #[wasm_bindgen(unchecked_param_type = "[string, string]")] words: Array,
        #[wasm_bindgen(unchecked_param_type = "PairingAcceptOptions | undefined")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        let request = Rc::clone(&self.request);
        future_to_promise(async move {
            let typed: Vec<String> = words.iter().filter_map(|w| w.as_string()).collect();
            let [first, second] = typed.as_slice() else {
                return Err(rejected(other("accept takes the two typed words")));
            };
            let options = match options.is_undefined() || options.is_null() {
                true => serde_json::Value::Null,
                false => js_sys::JSON::stringify(&options)
                    .ok()
                    .and_then(|t| t.as_string())
                    .and_then(|t| serde_json::from_str(&t).ok())
                    .unwrap_or(serde_json::Value::Bool(false)),
            };
            let spaces = accept_spaces(&options).map_err(rejected)?;
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let added = engine
                .accept_account_request(&request, [first, second], &spaces)
                .await
                .map_err(refused)?;
            let added: Vec<String> = added.iter().map(ToString::to_string).collect();
            Ok(super::js(&serde_json::json!({ "added": added })))
        })
    }

    /// Declines the request, also before it was challenged, which tells the requesting side.
    #[wasm_bindgen(unchecked_return_type = "Promise<void>")]
    pub fn decline(&self) -> Promise {
        let request = Rc::clone(&self.request);
        future_to_promise(async move {
            request.decline().await.map_err(|e| refused(e.into()))?;
            Ok(JsValue::UNDEFINED)
        })
    }
}

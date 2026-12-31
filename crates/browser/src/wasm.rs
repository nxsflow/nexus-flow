//! The bindings manufakt.io's worker calls (wasm32 only), as agreed with manufakt.io on
//! 2026-12-14 (NXS-398):
//!
//! ```ts
//! openInMemory(): Promise<BrowserEngine>
//! openPersistent(name: string): Promise<BrowserEngine>
//! openForPairing(name: string): Promise<BrowserEngine>
//! exists(name: string): Promise<DatabaseKind | null>
//! invitationFingerprint(invitation: string): Promise<{ fingerprint: string; words: string[] }>
//! engine.invitation(): { invitation: string; fingerprint: string; words: string[] }
//! engine.identity(): Promise<string | null>
//! engine.recoveryCode(): Promise<RecoveryCode | null>
//! engine.waitForPairing({ identity, relayUrl, relayToken }): Promise<PairingWait>
//! engine.pairThroughRelay({ invitation, relayUrl, relayToken }): Promise<string>
//! engine.requestPairing({ identity, relayUrl, relayToken }): Promise<PairingRequest>
//! engine.pairingRequests({ relayUrl, relayToken }): Promise<PairingRequests>
//! engine.handOver({ port, state, mac }): Promise<{ status: number; text: string }>
//! engine.sync({ spaceId?, relayUrl, relayToken: () => Promise<string>, admission?: (identity) => Promise<string>, onStatus?: (status) => void }): Promise<void>
//! engine.reconnect(): Promise<void>
//! engine.syncState(): Promise<{ connection, unconfirmed, error }>
//! engine.tickets(spaceId): Promise<Board>
//! engine.onChange((spaceId, changed: Change[]) => void): () => void
//! engine.factoryParts(spaceId): Promise<FactoryPart[]>
//! engine.factoryPart(spaceId, target, at?): Promise<FactoryPart | null>
//! engine.factoryHistory(spaceId, target): Promise<FactoryChange[]>
//! engine.factoryProposals(spaceId, status?): Promise<FactoryProposal[]>
//! engine.factoryProposal(spaceId, key): Promise<FactoryProposal | null>
//! engine.goals(spaceId): Promise<Goal[]>
//! engine.goal(spaceId, key): Promise<Goal | null>
//! engine.decisions(spaceId, filter?): Promise<DecisionItem[]>
//! engine.decision(spaceId, handle): Promise<Decision | null>
//! engine.factoryAccept(spaceId, key): Promise<FactoryProposal>
//! engine.factoryDecline(spaceId, key, why): Promise<FactoryProposal>
//! engine.factoryEdit(spaceId, target, markdown, why, { baseVersion }?): Promise<FactoryPart>
//! engine.factoryInstall(spaceId): Promise<FactoryInstall>
//! engine.spaces(): Promise<{ spaceId: string; relayUrl: string | null; kind: string | null; isDefault: boolean; name: string | null; host: string | null; org: string | null; repo: string | null }[]>
//! engine.board(spaceId, filter?: { held?, repository?, all? }): Promise<BoardEntry[]>
//! engine.boardEntry(spaceId, key): Promise<BoardEntry | null>
//! engine.boardForTicket(spaceId, repository, ticket): Promise<BoardEntry[]>
//! engine.boardDone(spaceId, key, comment?), boardReply(spaceId, key, body),
//!   boardPriority(spaceId, key, priority, reason?), boardReopen(spaceId, key, reason),
//!   boardClose(spaceId, key, reason): Promise<BoardEntry>
//! engine.repositories(spaceId): Promise<{ name: string; space: string; left: boolean; ticketLink: string | null }[]>
//! engine.requests(spaceId, repository, filter?: { direction?, status?, all? }): Promise<Request[]>
//! engine.request(spaceId, repository, request): Promise<RequestDetail | null>
//! engine.requestAccept(spaceId, repository, request, comment?), requestDecline(spaceId, repository, request, reason),
//!   requestDone(spaceId, repository, request, comment?), requestReopen(spaceId, repository, request, reason),
//!   requestComment(spaceId, repository, request, body): Promise<RequestDetail>
//! engine.findRepositorySpaces({ host, org, repo }): Promise<{ own: FoundSpace[]; others: FoundSpace[] }>
//! engine.createRepositorySpace({ host, org, repo }): Promise<HeldSpace>
//! engine.close(): Promise<void>
//! signSessionAccount(key, { identity, member, code }): Promise<{ id: string; sig: string }>
//! discardPairing(engine): Promise<void>
//! ```
//!
//! A promise rejects with `{ kind, message }`, `kind` one of `pairing-refused`, `relay`,
//! `storage-unavailable`, `storage-failed`, `storage-lost`, `not-for-pairing`, `not-allowed`,
//! `pairing-expired`, `pairing-lapsed`, `pairing-withdrawn`, `pairing-answered`,
//! `pairing-not-waiting`, `pairing-declined`, `wrong-word`, `no-mailbox`, `invalid`,
//! `invalid-certificate`, `not-a-coordination-space`, `loopback-blocked`, `conflict`, `not-open`,
//! `not-found`, `factory-version-moved`, `factory-history-broken`, one of the
//! board's refusals in kebab case such as `board-transition-not-allowed`,
//! `request-transition-not-allowed`, or `other`
//! ([`crate::Failure`]); a `wrong-word` carries `position` and `triesLeft` too
//! ([`crate::Rejection`]), and a refusal of the board's `code`, RFC 0014's code verbatim
//! (NXS-651), as does `not-a-coordination-space` from `addSession` (NXS-659). A
//! `request-transition-not-allowed` carries `code`, the request's `status`, the `transition` asked
//! for and `bySide` (NXS-676). A `factory-version-moved` from `factoryEdit` carries `code` and
//! `currentVersion`, and a `factory-history-broken` from `factoryPart` with `at`,
//! `factoryHistory` or `factoryAccept` carries `code` (NXS-693, the typings' `FactoryRefusal`). A malformed
//! space id is `invalid` in every call that takes one.
//!
//! `openPersistent(name)` (NXS-522) opens the database `name` on OPFS, with its keys in
//! IndexedDB: after a reload the same name opens the same member, with the spaces and tickets it
//! holds, so the page syncs again without a new pairing. A name is 1 to 64 of `a`-`z`, `0`-`9`,
//! `-` and `_`. One tab of the origin at a time: while one worker holds the database, an open in
//! another tab rejects with `storage-failed`, and `close()` gives it back. A browser without OPFS
//! rejects with `storage-unavailable`, and a database whose files the browser dropped with
//! `storage-lost`; nothing falls back to memory.
//!
//! **`openPersistent` reopens a database of either kind** (NXS-579). `openPersistent(name)` under
//! a name not opened before creates an account and nothing else: the browser is that account's
//! first device (RFC 0012, "When the browser creates the account"). `openForPairing(name)` under a
//! name not opened before makes a database that waits to be paired into an account another device
//! holds. Every later open of either database is `openPersistent(name)`, so the page need not
//! remember which opener made it: it reopens the account with its account space and its recovery
//! code until the person confirmed it, and a pairing database with the account it was paired
//! into, or still waiting, without creating an account space of its own, also before the
//! account's account space reached it. `openForPairing` on a database that created or recovered
//! its account rejects with `not-for-pairing` and changes nothing: reopened for pairing, it would
//! create no account space when it first pairs another device.
//! `openPersistent` under a name never opened creates a new account, so a page that does not know
//! what the browser holds asks `exists(name)` first (NXS-586): it resolves with `null` where the
//! browser holds no database under the name, `"account"` for a database that created or
//! recovered its account (reopen it with `openPersistent`; `openForPairing` refuses it),
//! `"paired"` for a pairing database a device of the account paired, and `"waiting"` for one that
//! still waits to be paired (either opener reopens those two). It answers the same while an engine
//! of this worker holds the name open, and that engine keeps reading and writing. It creates
//! nothing and changes nothing: under a name not opened before it opens no database, draws no keys and leaves the
//! name free for either opener. It takes the origin's storage as an open does, so it rejects with
//! `storage-unavailable` and `storage-failed` as an open would, and gives the storage back unless
//! an engine of the worker holds it. A name whose files the browser dropped while it kept the keys
//! resolves with `null`, and an open of it then rejects with `storage-lost`. `pairThroughRelay` works on the account's own database: it holds the account key that
//! pairs another device. A database opened for pairing holds no account key until it was paired,
//! and is refused with `not-allowed`. `recoveryCode()` gives the code of the account the database
//! created; [`recovery`] has it in full.
//!
//! An engine syncs and reads every space its database holds (NXS-551): a device of the person's
//! account follows into every space the account's devices administer, so one database holds
//! several. The database syncs all of them through the one relay the page gives `sync`.
//! `sync({ spaceId })` waits for the membership of that space to arrive, then until it is caught
//! up; `sync()` without `spaceId` waits until every space the relay told the member of is caught
//! up, and resolves once it is connected when the member is in no space yet. That is the one sync
//! of an account the browser created, which holds no space yet: afterwards another
//! device pairs into the account through the relay (`waitForPairing` there, `pairThroughRelay`
//! here; NXS-572). Either
//! takes the engine in short turns, so a `tickets` call meanwhile answers from what the database
//! holds. `tickets(spaceId)` reads any space the database holds, an empty board for one it does
//! not hold yet. `onChange(listener)` calls `listener(spaceId, changed)` once per space whose data
//! a sync changed: the space it named, or each space the database holds but its factory spaces.
//! `changed` names what did, any of `tickets`, `goals`, `decisions`, `factory`, `proposals`,
//! `board` and `requests`; a
//! change in a factory space is named under the space it belongs to, as `factory`, and the first
//! sync of a space names every kind (RFC 0013, "The browser package"). A listener that takes only
//! `spaceId` keeps working. The `factory*` reads are [`crate::factory`]'s, `goals` and `goal`
//! [`crate::goals`]'s, `decisions` and `decision` [`crate::decisions`]'s; a ticket's `goals` are
//! the goals it serves, resolved in the coordination space that holds them. `factoryAccept`,
//! `factoryDecline` and `factoryEdit` write as `nxs factory accept`, `decline` and `edit` do, on
//! the person's device the browser is; an accept whose merge collides rejects with `conflict` and
//! names the blocks, and changes nothing. `factoryInstall` installs the shipped defaults into the
//! space's factory space as `nxs factory install` does, without the merge gate's workflow, which
//! needs a checkout.
//!
//! `sync` resolves once the spaces are caught up with the relay; it does not wait for the
//! member's own changes, since a change the relay refuses would keep it from ever resolving.
//! `syncState()` gives `{ connection, unconfirmed, error }` of the whole database, `unconfirmed`
//! the member's own changes the relay has not confirmed (NXS-667). `reconnect()` drops the relay
//! connection, or the attempt in progress, and connects at once, for a page whose tab became
//! visible again or whose network returned; the database stays open and a running `sync` keeps
//! waiting. Before the first `sync` it connects nothing.
//!
//! `relayToken` is called before each connection; its token goes into the relay URL as
//! `access_token`, and a token it fails to give makes `sync` reject with `relay`. `admission`,
//! when given, is called with the account's identity when the relay refused the genesis of a space the database created, as
//! `createRepositorySpace` creates one, and gives the admission manufakt.io's backend signs; the
//! space is admitted at that sync (NXS-607). Each call that reaches the relay replaces the
//! functions the last one gave. Without `admission`, or when it throws, is rejected or gives no
//! text, the SDK records `admission_failed` and the sync rejects with `not-admitted` instead of
//! waiting; the space's changes stay in the database, and a later sync with an admission pushes
//! them.
//!
//! `onStatus`, when given, is called after each turn that ended with a space not caught up yet
//! (NXS-509), with what the sync still waits on, for the first such space, or with `spaceId`
//! `null` while a sync of every space waits for the connection: `{ spaceId, connection, error, held,
//! initialSyncComplete, behind, unconfirmed, lastError, errorTurns }` ([`crate::Status`]). An
//! error the SDK reports in several turns of the sync keeps `lastError` set and counts up
//! `errorTurns`, also across the turns between, which report no error while the SDK reconnects.
//! A callback that throws does not stop the sync.
//!
//! `openForPairing(name)` (NXS-535; RFC 0012, "What the browser package builds") opens the
//! database `name` on OPFS as `openPersistent` does, but for pairing: a name not opened before
//! draws a member key and holds no account, so `identity()` is `null` until a device of the
//! person's account paired it. A pairing database a device of the account paired is reopened as
//! it is (NXS-586); one an earlier load left waiting is deleted and made new (NXS-608), since that
//! load's request can no longer be withdrawn. `openPersistent(name)` reopens either as it is. Its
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
//! the account, or `null` while the database waits to be paired. Without a channel for the
//! invitation, `requestPairing` posts a request to the account's mailbox and shows its 32 words,
//! and a device of the account follows its requests with `pairingRequests` and accepts one with
//! the two words the person types; a device of the account pairs a waiting one with
//! `pairThroughRelay`. [`pairing`] has them in full.
//!
//! `handOver({ port, state, mac })` (NXS-564; RFC 0012, "The browser joins") hands the database's
//! invitation to `nxs` on the loopback in the background while the page's wait runs: it signs it
//! under the run's `mac`, sends it with `fetch` to `http://127.0.0.1:<port>/pair`, and resolves
//! with the loopback's answer once the pairing ended, `status` 200 when `nxs` paired the browser,
//! 400 when it refused the message, 502 when the pairing failed. It rejects with
//! `loopback-blocked` when the browser blocked the request or the person denied the permission,
//! so the page takes the fallback's new tab. [`hand_over`] has it in full.
//!
//! `spaces()` lists the spaces the database holds that a page reads (NXS-522): those of
//! nexus-flow's model its member is a member of, without its own account space. `relayUrl` is the
//! relay URL the page last gave `sync`, without the token, or `null` before a sync: the database
//! syncs every space through that one relay. `kind` is `repository`, `coordination`, `ad-hoc` or
//! `factory` (a repository's or coordination's factory space, RFC 0013, which is no project and
//! has no board), or `null` when the space's kind is not known, and `name` a repository space's name as
//! a coordination space the database holds records it, else `null` (NXS-551). `host`, `org` and
//! `repo` are a repository space's origin, the git remote `origin` cut into its parts, case kept
//! but the host's, from which a page names a board `<org>/<repo>`; all three are `null` for a space
//! without an origin, never empty strings (NXS-553; RFC 0012, "The repository's origin in the
//! space"). `isDefault` marks the account's default coordination space (NXS-651).
//!
//! **The owner's board** (NXS-651; RFC 0014, "The browser package"): `board`, `boardEntry` and
//! `boardForTicket` read the board of the coordination space the page names, `repositories` its
//! repository records and `goals`/`goal` its goals with their `targetDate`; a space that is no
//! coordination space answers `[]` or `null`. The five writes run the same checks as
//! `nxs needs-owner`, as a person's device, and answer the entry as it now is; a refusal rejects
//! with a kebab-case `kind`, such as `board-transition-not-allowed`, and RFC 0014's code verbatim
//! as `code`, such as `board_transition_not_allowed`. `entryLink` is built from the relay URL the
//! page last gave `sync`. `onChange` names a change of the board as `board`.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use js_sys::{Function, Promise, Reflect, JSON};
use nexus_flow_facade::{
    CaughtUpError, Engine, Error, Invited, RecoveryCode, RelayError, SpaceId, SpaceKind,
};
use serde::Serialize;
use tokio::sync::Mutex;
use wasm_bindgen::prelude::*;
use wasm_bindgen::JsCast;
use wasm_bindgen_futures::{future_to_promise, JsFuture};

mod hand_over;
mod pairing;
mod recovery;
mod session;

use crate::{
    board_entry_of, board_for_ticket_of, board_of, board_refusal, board_write, changed,
    database_kind, decision, decisions, factory_accept, factory_decline, factory_edit,
    factory_history, factory_install, factory_part, factory_parts, factory_proposal,
    factory_proposals, failure, goal, goals, invitation_fingerprint, other, read_of, relay_url,
    replaced_at_open, repositories_of, request_of, request_write, requests_of, snapshot, spaces,
    Board, BoardQuery, BoardWrite, DecisionsFilter, Failure, Held, RequestQuery, RequestWrite,
    Snapshot, Turns,
};

/// How long `sync` holds the engine in one turn before it lets a read in.
const TURN: Duration = Duration::from_millis(250);

/// The relay a `sync` named, by engine: its URL, the function that gives a token, and the
/// function that gives an admission for the account, when the page gave one (NXS-607).
struct Relay {
    url: String,
    token: Function,
    admission: Option<Function>,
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

/// An admission for the account `identity`, from the `admission` function of the engine `id`'s
/// relay options (NXS-607). The SDK asks for one when the relay refused the genesis of a space the
/// database created. Without such a function, or when it throws, is rejected or gives no text, there
/// is none: the SDK records `admission_failed`, and the sync rejects with `not-admitted`.
async fn admission_of(id: u32, identity: String) -> Result<String, RelayError> {
    let admission = RELAYS.with(|r| {
        r.borrow()
            .get(&id)
            .and_then(|relay| relay.admission.clone())
    });
    let admission = admission.ok_or(RelayError::Unavailable)?;
    let answer = admission
        .call1(&JsValue::UNDEFINED, &JsValue::from_str(&identity))
        .map_err(|_| RelayError::Unavailable)?;
    JsFuture::from(Promise::resolve(&answer))
        .await
        .map_err(|_| RelayError::Unavailable)?
        .as_string()
        .filter(|admission| !admission.is_empty())
        .ok_or(RelayError::Unavailable)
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
    /// What the last sync read of each space, to tell what a sync changed.
    shown: RefCell<HashMap<SpaceId, Snapshot>>,
    listeners: RefCell<Vec<(u32, Function)>>,
    next_listener: Cell<u32>,
    /// The recovery codes `recoveryCode` gave, which hold the database open: the page's objects
    /// reach them only weakly, so `close()` drops them with the database (NXS-572).
    codes: RefCell<Vec<Rc<RecoveryCode>>>,
    /// The database's name in this browser; `None` for one in memory.
    name: Option<String>,
    /// The open request `requestPairing` gave, which holds the database open: the page's object
    /// reaches it only weakly, so `close()` and `discardPairing` drop it with the database.
    request: RefCell<Option<Rc<nexus_flow_facade::AccountPairingRequest>>>,
}

impl Inner {
    /// The board of the space `space`; empty while the database holds none of it.
    async fn board(&self, space: SpaceId) -> Result<Board, JsValue> {
        let mut guard = self.engine.lock().await;
        let engine = guard.as_mut().ok_or_else(closed)?;
        read_of(engine, space)
            .await
            .map_err(|e| rejected(failure(&e)))
    }

    /// The spaces the database holds, each with the relay the engine syncs through.
    async fn spaces(&self) -> Result<Vec<Held>, JsValue> {
        let guard = self.engine.lock().await;
        let engine = guard.as_ref().ok_or_else(closed)?;
        let held = engine
            .listed_spaces()
            .await
            .map_err(|e| rejected(failure(&e)))?;
        let default = engine
            .default_coordination()
            .await
            .map_err(|e| rejected(failure(&e)))?;
        Ok(spaces(&held, self.relay().as_deref(), default))
    }

    /// The relay URL the page last gave `sync`, without the token; `None` before a sync.
    fn relay(&self) -> Option<String> {
        RELAYS.with(|r| r.borrow().get(&self.id).map(|relay| relay.url.clone()))
    }

    /// Syncs the space `space`, or every space the database holds when it is `None`, through
    /// `relay`, then tells the listeners of each space whose board changed.
    async fn sync(
        &self,
        space: Option<SpaceId>,
        relay: Relay,
        on_status: Option<Function>,
    ) -> Result<(), JsValue> {
        RELAYS.with(|r| r.borrow_mut().insert(self.id, relay));
        let mut turns = Turns::default();
        loop {
            let mut guard = self.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let waited = match space {
                Some(space) => engine.caught_up(space, Some(TURN)).await,
                None => engine.all_caught_up(Some(TURN)).await,
            };
            match waited {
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
        let synced = {
            let guard = self.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            let listed = engine
                .listed_spaces()
                .await
                .map_err(|e| rejected(failure(&e)))?;
            // A factory space's changes are named under the space it belongs to.
            let read: Vec<SpaceId> = listed
                .iter()
                .filter(|l| l.kind != Some(SpaceKind::Factory))
                .map(|l| l.space)
                .collect();
            match space {
                Some(space) => read.into_iter().filter(|s| *s == space).collect(),
                None => read,
            }
        };
        for space in synced {
            let now = {
                let mut guard = self.engine.lock().await;
                let engine = guard.as_mut().ok_or_else(closed)?;
                snapshot(engine, space).await.map_err(rejected)?
            };
            let changed = changed(self.shown.borrow().get(&space), &now);
            if !changed.is_empty() {
                self.shown.borrow_mut().insert(space, now);
                self.changed(space, &changed);
            }
        }
        Ok(())
    }

    /// Calls every listener with the space `space` and what of it changed.
    fn changed(&self, space: SpaceId, changed: &[&str]) {
        let listeners: Vec<Function> = self
            .listeners
            .borrow()
            .iter()
            .map(|(_, f)| f.clone())
            .collect();
        let id = JsValue::from_str(&space.to_string());
        let changed = js(&changed);
        for listener in listeners {
            let _ = listener.call2(&JsValue::UNDEFINED, &id, &changed);
        }
    }

    /// Runs `read`, a read or a write, on the engine once it has the turn.
    async fn read<T: Serialize, E: Serialize>(
        &self,
        read: impl AsyncFnOnce(&mut Engine) -> Result<T, E>,
    ) -> Result<JsValue, JsValue> {
        let mut guard = self.engine.lock().await;
        let engine = guard.as_mut().ok_or_else(closed)?;
        Ok(js(&read(engine).await.map_err(|e| js(&e))?))
    }
}

#[wasm_bindgen(typescript_custom_section)]
const SYNC_TYPES: &str = r#"
/**
 * What `exists(name)` resolves with for a name the browser holds a database under (NXS-586):
 * `"account"`, a database that created or recovered its account, which `openPersistent` reopens
 * and `openForPairing` refuses with `not-for-pairing`; `"paired"`, a database opened for pairing
 * that a device of the account paired; `"waiting"`, one opened for pairing that holds no account
 * yet. Either opener reopens a `"paired"` or `"waiting"` database as it is. A name the browser
 * holds nothing under resolves with `null`: `openPersistent` creates an account there, and
 * `openForPairing` a database that waits to be paired.
 */
export type DatabaseKind = "account" | "paired" | "waiting";

/**
 * What `syncState()` resolves with (NXS-667), for the whole database: `sync` does not wait for
 * the member's own changes, so a page reads `unconfirmed` to know they reached the relay.
 */
export interface SyncState {
  /** The relay connection; `"paused"` before the first `sync`. */
  connection: "connected" | "connecting" | "offline" | "paused" | "none" | "unknown";
  /** This member's changes the relay has neither confirmed nor refused. */
  unconfirmed: number;
  /** The SDK's sync error by its code, or null. */
  error: string | null;
}

/** What `sync` waits on after a turn a space is not caught up yet (NXS-509). */
export interface SyncStatus {
  /**
   * The space the sync waits for: the one it was given, or the first of every space not caught
   * up yet; null when the report names none, as while a sync of every space waits to connect.
   */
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

/**
 * What `tickets()` answers: the epics as projects, each with its tickets, and the tickets of no
 * listed epic, each in the `next` order, as `nxs ticket list --sort rank` gives it.
 */
export interface Board {
  projects: Project[];
  unassigned: TicketItem[];
}

/** An epic, with its child tickets in the `next` order. */
/**
 * An epic: its own ticket as a `TicketItem` shows it, ranked among the other items, with its
 * child tickets. Its `state` is the epic's own, not one derived from its tickets.
 */
export interface Project extends TicketItem {
  tickets: TicketItem[];
}

/**
 * A ticket as the board shows it (NXS-526), read-only. Every key is there, null or empty when
 * unset, but `resolution`, which an unresolved ticket leaves out.
 */
export interface TicketItem {
  /** The object id. */
  id: string;
  key: string;
  title: string;
  status: "open" | "in_progress" | "closed";
  resolution?: "done" | "canceled" | "replaced";
  /** Where it stands, read from the store's derived state. */
  state: "in_progress" | "on_main" | "done" | "canceled" | "replaced" | "blocked" | "deferred" | "ready" | "open";
  /**
   * Its position in the `next` order, as `nxs ticket list --sort rank` lists every unarchived
   * ticket of the space, 0 first: status (claimed work first), the goal in focus, priority (unset
   * after P4), type, due date, key. It counts across the whole space, epics included, so it sorts
   * the tickets of several projects into one lane; within a project it rises but can skip.
   */
  rank: number;
  /** Markdown. */
  description: string;
  design: string;
  /** The acceptance criteria. */
  completionCriterion: string;
  /** Why it was closed; null while it never was. */
  closingComment: string | null;
  labels: string[];
  /** The ordinal 0 (P0) to 4 (P4). */
  priority: number | null;
  assignee: Person | null;
  /** The key of its epic. */
  parent: string | null;
  /** The times, RFC 3339. */
  due: string | null;
  deferUntil: string | null;
  createdAt: string | null;
  updatedAt: string | null;
  closedAt: string | null;
  /** The tickets it depends on, in key order, then those it contributes to. */
  deps: Link[];
  /** The tickets that depend on it, in key order, then those that contribute to it. */
  dependents: Link[];
  /** Oldest first. */
  notes: Remark[];
  /** The goals it serves, in the order of its references, a moved goal followed to where it went. */
  goals: GoalLink[];
}

/** A goal a ticket serves; key and title null, status "unknown", for a goal the database does not hold. */
export interface GoalLink {
  key: string | null;
  title: string | null;
  status: GoalStatus | "unknown";
  space: "repository" | "coordination";
  /** The repository goal a moved goal came through, each part null where the database does not hold what names it; null for a goal that did not move. */
  movedFrom: { repository: string | null; key: string | null } | null;
}

/** Who holds a ticket or wrote a note, by name; never a member id or an account fingerprint. */
export interface Person {
  kind: "member" | "person" | "text";
  /** A member's tag, such as `ka`, or the text v1 kept; null for a person, and for a member with no tag or no longer one of the space. */
  name: string | null;
  /** The member's role, such as `coder`; `owner` for the owner's account. */
  role: string | null;
  /** For a member: `device` for a person's device, `agent` (such as pm) or `subAgent` (a role session); null otherwise, and for a member no longer one of the space. With `role` and `name`, a page writes "pm (yr)" or "owner". */
  memberKind: "device" | "agent" | "subAgent" | null;
}

/** An edge to another ticket: `dependsOn` blocks, `contributesTo` does not. */
export interface Link {
  key: string;
  kind: "dependsOn" | "contributesTo";
}

/** A note on a ticket. */
export interface Remark {
  /** null when the note names no author. */
  author: Person | null;
  /** RFC 3339. */
  createdAt: string | null;
  /** Markdown. */
  text: string;
}

/** A space `spaces()` lists (NXS-522, NXS-551, NXS-553). */
export interface HeldSpace {
  spaceId: string;
  /** The relay URL the page last gave `sync`, without the token; null before a sync. */
  relayUrl: string | null;
  /**
   * The space's kind, as its marker names it; null when it is not known. Only "repository" is a
   * project with tickets, and only "coordination" holds the owner's board. "factory" (RFC 0013)
   * is the factory space beside a repository or coordination space, and "ad-hoc" a session's:
   * neither is a project, so a page does not list them as projects.
   */
  kind: "repository" | "coordination" | "ad-hoc" | "factory" | null;
  /**
   * Whether it is the account's default coordination space, which holds the repositories in no
   * group (RFC 0014, "The browser package"); false for every other space.
   */
  isDefault: boolean;
  /**
   * A repository space's name, as a coordination space the database holds records it; null for
   * every other space, and for a repository space no held coordination space names.
   */
  name: string | null;
  /** The repository's host, lower case, such as "github.com"; null without an origin. */
  host: string | null;
  /** Every path segment but the last, such as "nxsflow" or "group/subgroup"; null without an origin. */
  org: string | null;
  /** The repository's name, without ".git"; null without an origin. */
  repo: string | null;
}

/**
 * What `onChange` names as changed in a space, its factory space's changes under it; `board` for
 * a change of the owner's board, under the coordination space that holds it (RFC 0014);
 * `requests` for a request opened, a status changed or a comment added, under the coordination
 * space too (RFC 0009). It names the kind, not the request: the page reads again.
 */
export type Change = "tickets" | "goals" | "decisions" | "factory" | "proposals" | "board" | "requests";

/** A proposal's status. */
export type ProposalStatus = "open" | "accepted" | "declined" | "withdrawn";

/** Where a change to a rule came from. */
export type ChangeSource = "person" | "shipped-default" | "import";

/** A part of a space's factory (RFC 0013, "The browser package"). */
export interface FactoryPart {
  /** As a proposal names it: "factory", "config", "genesis", "role:pm", … */
  target: string;
  kind: "text" | "genesis" | "role";
  /** The role's name, for a role; null otherwise. */
  name: string | null;
  /** For a role: whether it is retired. Always false for a text. */
  retired: boolean;
  /** The version, as a change's `version`. */
  version: string;
  /** The text as Markdown, a role with its `prime` block as front matter. Left out by `factoryParts`. */
  markdown?: string;
  /** The newest change; null for a text no change record names. */
  lastChange: { at: string; by: Person; why: string; source: ChangeSource } | null;
  /** The keys of the open proposals for this part, oldest first. */
  openProposals: string[];
  /** The `nxs factory install` state, from the shipped hashes: a role no default ships is "team" or "retired"; null for GENESIS, which no install writes. */
  installState: "current" | "older_default" | "team" | "retired" | null;
}

/** The options of `factoryEdit` (NXS-693). */
export interface FactoryEditOptions {
  /**
   * The version the text was written against, as a part's `version`. When the part is at
   * another version, or has no text, nothing is written and the call rejects with
   * `factory-version-moved` and the `currentVersion`. Left out, the edit writes over whatever
   * stands. It compares with what this database holds while no other call of this page writes,
   * so an edit made on another device goes unseen when it is not synced yet or when the running
   * sync takes it in between the check and the write. Both edits are then written, as without
   * `baseVersion`, and the one that lost still shows in `factoryHistory`: the newer of the two
   * changes has `gap`, since both name the same `previous`.
   */
  baseVersion?: string;
}

/**
 * What a factory call rejects with besides `{ kind, message }`, each with its code as `nxs`
 * names it (NXS-693): `factory-version-moved` from `factoryEdit` with a `baseVersion` the part
 * is no longer at, `currentVersion` the version it is at, null while it has no text; and
 * `factory-history-broken` from `factoryPart` with `at`, `factoryHistory` and `factoryAccept`,
 * for a version that cannot be rebuilt from the part's changes, as after an edit no change
 * records.
 */
export type FactoryRefusal =
  | { kind: "factory-version-moved"; code: "factory_version_moved"; message: string; currentVersion: string | null }
  | { kind: "factory-history-broken"; code: "factory_history_broken"; message: string };

/** What `factoryInstall` answers: each shipped part, in bytewise order, with the state the install found it in. */
export interface FactoryInstall {
  parts: { part: string; state: "written" | "current" | "older_default" | "team" | "retired" }[];
}

/** One change of a part. */
export interface FactoryChange {
  target: string;
  previous: string | null;
  version: string;
  /** The unified diff, as stored. */
  diff: string;
  why: string;
  source: ChangeSource;
  /** The proposal's key, the ticket's key; null when none. */
  proposal: string | null;
  ticket: string | null;
  by: Person;
  at: string;
  /** true when `previous` is not the version before it in the chain. */
  gap: boolean;
}

/** A proposal to change a part. */
export interface FactoryProposal {
  key: string;
  target: string;
  baseVersion: string | null;
  /** Whether the target moved on since `baseVersion`, so accepting may conflict. */
  stale: boolean;
  why: string;
  ticket: string | null;
  status: ProposalStatus;
  statusAt: string | null;
  statusBy: Person | null;
  statusComment: string | null;
  createdAt: string;
  createdBy: Person;
  /** Left out by `factoryProposals`. */
  markdown?: string;
  diff?: string;
}

/** A goal's status. */
export type GoalStatus = "proposed" | "focus" | "later" | "reached" | "dropped" | "moved";

/**
 * A goal of a space (RFC 0013, "The browser package", "Goals"), with its target date (RFC 0014).
 * `goals` and `goal` read the space's own goals, of a repository space or a coordination space.
 * A coordination goal names its `consumer` and its `contributors`. A goal moved to the
 * coordination is `"moved"` with `movedTo`; the coordination goal names it in `movedFrom`.
 */
export interface Goal {
  key: string;
  title: string;
  description: string | null;
  reachedWhen: string | null;
  /** The date it is to be reached by, `YYYY-MM-DD`; null for none (RFC 0014). */
  targetDate: string | null;
  status: GoalStatus;
  /** Its place among the goals in focus, 1 first; null out of focus. */
  position: number | null;
  statusAt: string | null;
  statusBy: Person | null;
  statusComment: string | null;
  owner: Person | null;
  /** In a coordination space: the repository it serves, by name; null in a repository space and for a coordination goal added before goals named one. */
  consumer: string | null;
  /** In a coordination space: the contributing repositories, by name, in the order they were added. */
  contributors: string[];
  /** Where a moved goal went; null unless `moved`. Key and title null where the database does not hold it. */
  movedTo: { key: string | null; title: string | null } | null;
  /** Where it came from: the repository's name and the repository goal's key, each null where the database does not hold what names it; null unless moved here. */
  movedFrom: { repository: string | null; key: string | null } | null;
  conflict: boolean;
}

/** What `decisions` selects; the filters combine. */
export interface DecisionsFilter {
  /** Leave out the decisions another decision supersedes. */
  current?: boolean;
  /** Only the decisions about this ticket, goal or request, by its label as written. */
  ticket?: string;
  topic?: string;
  /** Only the decisions made on or after this day, YYYY-MM-DD. */
  since?: string;
}

/** Another decision, by object id and handle. */
export interface DecisionLink {
  id: string;
  handle: string;
}

/** One line of the decisions' index, as `nxs decision list` prints it, with who decided and why. */
export interface DecisionItem {
  id: string;
  handle: string;
  date: string;
  /** The ticket part as written: "no ticket", a list or a range. */
  tickets: string;
  title: string;
  inForce: boolean;
  /** null when it is not known. */
  onMain: boolean | null;
  supersededBy: DecisionLink[];
  decidedBy: string;
  why: string;
}

/** One decision in full, as `nxs decision show` prints it. */
export interface Decision extends DecisionItem {
  subjects: { label: string; kind: "ticket" | "goal" | "request"; space: string | null; object: string | null; status: "ok" | "notAccessible" | "missing" | null }[];
  insteadOf: string;
  topics: string[];
  /** Markdown; empty when there is none. */
  body: string;
  supersedes: DecisionLink[];
  pr: string | null;
  author: Person;
  edited: boolean | null;
  deleted: boolean;
}

/** The filter of `board(spaceId, filter?)`, as the flags of `nxs needs-owner list`. */
export interface BoardFilter {
  /** Adds the held entries. */
  held?: boolean;
  /** Only the entries of the repository of this name. */
  repository?: string;
  /** Every entry of every state. */
  all?: boolean;
}

/**
 * An entry of the owner's board (RFC 0014, "The browser package"). `board`, `boardEntry` and
 * `boardForTicket` read the board of a coordination space; any other space has none, and they
 * answer `[]` and `null` there. A refused write rejects with a kebab-case `kind`, such as
 * `board-transition-not-allowed`, and RFC 0014's code verbatim as `code`.
 */
export interface BoardEntry {
  key: string;
  kind: "pr" | "ticket" | "other";
  /** The posting repository, by its record's name. */
  repository: string;
  pr: number | null;
  /** The head pm handed over, and the first one checked; null until the first check. */
  head: string | null;
  firstHead: string | null;
  /** head differs from firstHead: "new since posted". */
  changed: boolean;
  /** The ticket's key and priority (0 to 4), from the ticket or its snapshot. */
  ticket: string | null;
  ticketPriority: number | null;
  /** Shown as plain text; never fetched. */
  url: string | null;
  /** Derived from the repository's origin and `pr`, or from `ticket`; null when none can be built. */
  link: string | null;
  /** Opens the entry in the relay's browser interface; null without one. */
  entryLink: string | null;
  summary: string;
  goal: {
    key: string;
    title: string;
    /** Its place among the goals in focus of its space; null when not in focus. */
    position: number | null;
    targetDate: string | null;
    space: "coordination" | "repository";
    /** Read from the goal itself, or from the entry's snapshot. */
    source: "ref" | "snapshot";
  } | null;
  /** 0 to 4. */
  priority: number;
  state: "open" | "done" | "closed";
  turn: "owner" | "pm" | null;
  shown: boolean;
  held: { reason: HeldReason; entries: string[] } | null;
  code: boolean;
  expedite: boolean;
  waitingSince: string | null;
  replies: number;
  chat: string | null;
  createdAt: string;
  createdBy: Person;
  stateAt: string | null;
  stateBy: Person | null;
  conflict: boolean;
  /** Only from `boardEntry`. */
  thread?: { kind: "reply" | "state"; body: string; side: "person" | "pm"; author: Person; at: string }[];
  check?: { head: string; state: "open" | "closed" | "merged"; checks: "green" | "pending" | "failed"; mergeable: "clean" | "conflict" | "unknown"; at: string } | null;
}

export type HeldReason = "merged" | "not_checked" | "head_moved" | "checks_pending" | "checks_failed" | "conflict_base" | "conflicts_with" | "lane_busy";

/**
 * A repository record of a coordination space, as `nxs repository list` gives it; `repositories`
 * answers `[]` for any other space.
 */
export interface Repository {
  name: string;
  /**
   * The repository's space id, as `nxs repository list` gives it: names can repeat across
   * coordination spaces, the id does not.
   */
  space: string;
  left: boolean;
  /** The ticket link, with `{ticket}` where the ticket's key goes; null without one. */
  ticketLink: string | null;
}

/** A request's status (RFC 0009, "Status"). */
export type RequestStatus = "open" | "accepted" | "declined" | "done";

/**
 * A move of a request's status (RFC 0009, "Status"): the receiving side (the request's `to`)
 * accepts an open request, declines an open or accepted one, and marks an accepted one done; the
 * requesting side (its `from`) reopens a declined or done one. `decline` and `reopen` need a
 * reason.
 */
export type RequestTransition = "accept" | "decline" | "done" | "reopen";

/** The filter of `requests(spaceId, repository, filter?)`, as the flags of `nxs request list`. */
export interface RequestFilter {
  /** Only the requests to the repository (`incoming`) or from it (`outgoing`); both by default. */
  direction?: "incoming" | "outgoing";
  /** The statuses to give; `open` and `accepted` by default. */
  status?: RequestStatus[];
  /** Every request of the space, not only the repository's. */
  all?: boolean;
}

/**
 * A request between two repositories of a group (RFC 0009), as the repository the call names
 * sees it. `requests` and `request` read the requests of a coordination space; any other space
 * has none, and they answer `[]` and `null` there. A refused write rejects with a kebab-case
 * `kind`: `request-transition-not-allowed`, with `code: "request_transition_not_allowed"`, the
 * request's `status`, the `transition` asked for and `bySide`, true when RFC 0009's table has the
 * row but gives it to the other side; `not-found` for a request the space does not hold, and for
 * any write on a space that is no coordination space; `invalid` for an empty reason or comment,
 * and for a repository, filter or space id the package does not know; `conflict` when the
 * repository has left the group. A refusal writes nothing.
 */
export interface Request {
  id: string;
  /** The readable id, such as `ka.7`; `request` and the writes take it or `id`. */
  key: string;
  title: string;
  /** The repository that asks. */
  from: Repository;
  /** The repository asked, which decides. */
  to: Repository;
  /** As the repository the call names sees it: `incoming` when it is `to`, `outgoing` when it is `from`. */
  direction: "incoming" | "outgoing" | "other";
  status: RequestStatus;
  /** Whether two members changed the status at once; null until NoCentralDB can tell. */
  conflict: boolean | null;
  goal: { id: string; title: string; inFocus: boolean } | null;
  /** Who opened it, by tag, role and kind of member; never a member id. */
  openedBy: Person;
  /** RFC 3339 UTC. */
  openedAt: string;
  /** When the status last changed, RFC 3339 UTC. */
  statusAt: string;
  /** The thread entries of kind `comment`. */
  comments: number;
  /** What the repository the call names may take on it now, by RFC 0009's table and its side. */
  transitions: RequestTransition[];
}

/** An entry of a request's thread; no entry is ever changed, so the thread is the request's history. */
export interface ThreadEntry {
  id: string;
  /** A comment, or the record of a status change. */
  kind: "comment" | "status";
  /** For `kind: "status"`, the new status; null for a comment. */
  status: RequestStatus | null;
  /** Markdown: the comment, or the reason or comment the status change was written with. */
  body: string;
  author: Person;
  /** RFC 3339 UTC. */
  at: string;
}

/** A request with its body, thread and tickets, as `request` and the writes answer it. */
export interface RequestDetail extends Request {
  /** Markdown. */
  body: string;
  /** Oldest first; its `status` entries are the request's history. */
  thread: ThreadEntry[];
  /**
   * The tickets of the repository the call names that name this request; null when the browser
   * does not hold that repository's space.
   */
  tickets: RequestTicket[] | null;
}

/** A ticket of the repository's own for a request. */
export interface RequestTicket {
  /** The ticket's object id. */
  id: string;
  title: string;
  /** `serves` in the repository asked, `waits` in the one that asks. */
  relation: "serves" | "waits";
  /** RFC 0002's derived "done"; null when it cannot tell. */
  done: boolean | null;
  /** Always null: a browser has no checkout to tell what is on main. */
  onMain: null;
}

/** The options of `sync`. */
export interface SyncOptions {
  /**
   * The space to wait for, which may not be held yet: the sync waits for its membership to
   * arrive. Without it, the sync waits for every space the relay told the member of.
   */
  spaceId?: string;
  relayUrl: string;
  /** Called before each connection; its token goes into the relay URL as `access_token`. */
  relayToken: () => Promise<string>;
  /**
   * Called with the account's identity, 64 hex digits, when the relay refused the genesis of a
   * space this database created, as `createRepositorySpace` creates one; gives the admission
   * manufakt.io's backend signs (`relayApi.admission`). Without it, or when it gives none, the
   * sync rejects with `not-admitted`.
   */
  admission?: (identity: string) => Promise<string>;
  /** Called after each turn the space is not caught up yet, with what the sync waits on. */
  onStatus?: (status: SyncStatus) => void;
}
"#;

/// What `syncState()` resolves with (NXS-667).
#[derive(Serialize)]
struct SyncStateShown {
    connection: &'static str,
    unconfirmed: u64,
    error: Option<String>,
}

impl From<nexus_flow_facade::SyncState> for SyncStateShown {
    fn from(state: nexus_flow_facade::SyncState) -> Self {
        SyncStateShown {
            connection: state.connection,
            unconfirmed: state.unconfirmed,
            error: state.error,
        }
    }
}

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
async fn bound(id: u32, engine: Engine, name: Option<String>) -> BrowserEngine {
    let invited = engine.invitation().await;
    BrowserEngine {
        inner: Rc::new(Inner {
            id,
            engine: Mutex::new(Some(engine)),
            invited,
            shown: RefCell::new(HashMap::new()),
            listeners: RefCell::new(Vec::new()),
            next_listener: Cell::new(0),
            codes: RefCell::new(Vec::new()),
            name,
            request: RefCell::new(None),
        }),
    }
}

/// Opens a member database in memory with a fresh identity, whose keys stay in memory only.
#[wasm_bindgen(js_name = openInMemory)]
pub async fn open_in_memory() -> Result<BrowserEngine, JsValue> {
    let id = next_id();
    let engine = Engine::open_in_memory_with(move || url_of(id), move |i| admission_of(id, i))
        .await
        .map_err(|e| rejected(failure(&e)))?;
    Ok(bound(id, engine, None).await)
}

/// Opens the member database `name` in this browser (NXS-522): on OPFS, with its keys in
/// IndexedDB, so a reload opens the same member with the spaces and tickets it holds, and needs
/// no new pairing; a name not opened before is a new database that creates an account, whose
/// first device the browser is. It reopens a database of either kind (NXS-579): one it made, and
/// one `openForPairing` made, paired or still waiting, which creates no account space of its
/// own. One tab of the origin at a time. Rejects with `storage-unavailable`, `storage-failed` or
/// `storage-lost`, and never falls back to memory.
#[wasm_bindgen(js_name = openPersistent)]
pub async fn open_persistent(name: String) -> Result<BrowserEngine, JsValue> {
    let id = next_id();
    let engine = Engine::open_browser_with(&name, move || url_of(id), move |i| admission_of(id, i))
        .await
        .map_err(|e| rejected(failure(&e)))?;
    Ok(bound(id, engine, Some(name)).await)
}

/// Opens the database `name` in this browser for pairing (NXS-535): on OPFS, with its keys in
/// IndexedDB, as `openPersistent` does. Under a name not opened before it makes a new database,
/// which draws a member key and holds no account until a device of the person's account paired
/// it. A database an earlier load left waiting to be paired is deleted first, and a new one made
/// in its place (NXS-608; RFC 0012, "manufakt.io's constraints for the page", point 3): that load's
/// request cannot be withdrawn any more and stays listed on the account's devices until it
/// lapses, at most 10 minutes, and a new request needs a new member. A pairing database
/// a device of the account paired is reopened as it is (NXS-586); `openPersistent(name)` reopens
/// either kind as it is (NXS-579). A database that created or recovered its account rejects with
/// `not-for-pairing`, and nothing in it changes. One tab of the origin at a time.
#[wasm_bindgen(js_name = openForPairing)]
pub async fn open_for_pairing(name: String) -> Result<BrowserEngine, JsValue> {
    let held = Engine::browser_database(&name)
        .await
        .map_err(|e| rejected(failure(&e)))?;
    if replaced_at_open(held) {
        Engine::delete_browser_database(&name)
            .await
            .map_err(|e| rejected(failure(&e)))?;
    }
    let id = next_id();
    let admission = move |identity| admission_of(id, identity);
    let engine = Engine::open_browser_for_pairing_with(&name, move || url_of(id), admission)
        .await
        .map_err(|e| rejected(failure(&e)))?;
    Ok(bound(id, engine, Some(name)).await)
}

/// What this browser holds under the name `name` (NXS-586), so that a page chooses its opener
/// before it opens: `null` where no database was opened under it, `"account"` for one that
/// created or recovered its account, `"paired"` or `"waiting"` for one opened for pairing, also
/// while an engine of this worker holds it open. It creates nothing and changes nothing. Rejects with `storage-unavailable` or `storage-failed` as
/// an open would.
#[wasm_bindgen(unchecked_return_type = "Promise<DatabaseKind | null>")]
pub fn exists(name: String) -> Promise {
    future_to_promise(async move {
        let kind = Engine::browser_database(&name)
            .await
            .map_err(|e| rejected(failure(&e)))?;
        Ok(js(&database_kind(kind)))
    })
}

/// The fingerprint of a scanned invitation (NXS-685), `{ fingerprint, words }`: the same text and
/// the same 32 words as `engine.invitation()` gives on the device that shows the invitation, for
/// the person to compare on both screens. For an invitation of a device waiting to be paired it is
/// that device's own fingerprint, not the account's that `fingerprintWords()` gives. NoCentralDB
/// computes it; it needs no open database. A text that is no invitation rejects with `invalid`.
#[wasm_bindgen(
    js_name = invitationFingerprint,
    unchecked_return_type = "Promise<{ fingerprint: string; words: string[] }>"
)]
pub fn invitation_fingerprint_js(invitation: String) -> Promise {
    future_to_promise(async move {
        let read = invitation_fingerprint(&invitation).map_err(rejected)?;
        Ok(js(&read))
    })
}

/// The `baseVersion` of `factoryEdit`'s options: `None` without options or without the field; a
/// value that is no string rejects with `invalid`.
fn base_version(options: &JsValue) -> Result<Option<String>, JsValue> {
    if options.is_undefined() || options.is_null() {
        return Ok(None);
    }
    match field(options, "baseVersion")? {
        base if base.is_undefined() || base.is_null() => Ok(None),
        base => base.as_string().map(Some).ok_or_else(|| {
            rejected(Failure {
                kind: "invalid",
                message: "baseVersion is a version, as a part's version, and a string".to_owned(),
                code: None,
            })
        }),
    }
}

fn field(options: &JsValue, name: &str) -> Result<JsValue, JsValue> {
    Reflect::get(options, &JsValue::from_str(name))
        .map_err(|_| rejected(other(&format!("the options need {name}"))))
}

/// The relay the options `options` name, as `sync` and `waitForPairing` take it: `relayUrl`,
/// the function `relayToken` that gives a token before each connection, and the optional function
/// `admission` that gives an admission for the account's identity (NXS-607).
fn relay_of(options: &JsValue) -> Result<Relay, JsValue> {
    let url = field(options, "relayUrl")?
        .as_string()
        .ok_or_else(|| rejected(other("relayUrl is no string")))?;
    let token: Function = field(options, "relayToken")?
        .dyn_into()
        .map_err(|_| rejected(other("relayToken is no function")))?;
    let admission = match field(options, "admission")? {
        admission if admission.is_undefined() || admission.is_null() => None,
        admission => Some(
            admission
                .dyn_into::<Function>()
                .map_err(|_| rejected(other("admission is no function")))?,
        ),
    };
    Ok(Relay {
        url,
        token,
        admission,
    })
}

/// The filter of `decisions`, `None` when the page gave none; anything but such an object is
/// `invalid`.
fn filter_of(filter: &JsValue) -> Result<Option<DecisionsFilter>, JsValue> {
    if filter.is_undefined() || filter.is_null() {
        return Ok(None);
    }
    let invalid = || {
        rejected(Failure {
            kind: "invalid",
            message: "the filter is { current?, ticket?, topic?, since? }".to_owned(),
            code: None,
        })
    };
    let text = JSON::stringify(filter)
        .ok()
        .and_then(|t| t.as_string())
        .ok_or_else(invalid)?;
    serde_json::from_str(&text).map(Some).map_err(|_| invalid())
}

/// The filter `board(spaceId, filter?)` was given; none gives the default.
fn board_query(filter: Option<&js_sys::Object>) -> Result<BoardQuery, JsValue> {
    let Some(filter) = filter else {
        return Ok(BoardQuery::default());
    };
    let text = JSON::stringify(filter)
        .ok()
        .and_then(|t| t.as_string())
        .ok_or_else(|| rejected(other("the filter is no object")))?;
    serde_json::from_str(&text)
        .map_err(|e| rejected(other(&format!("the filter is not a board filter: {e}"))))
}

/// The filter `requests` takes; one that is no request filter is `invalid`.
fn request_query(filter: Option<&js_sys::Object>) -> Result<RequestQuery, JsValue> {
    let Some(filter) = filter else {
        return Ok(RequestQuery::default());
    };
    let invalid = |message: String| {
        rejected(Failure {
            kind: "invalid",
            message,
            code: None,
        })
    };
    let text = JSON::stringify(filter)
        .ok()
        .and_then(|t| t.as_string())
        .ok_or_else(|| invalid("the filter is no object".to_owned()))?;
    serde_json::from_str(&text)
        .map_err(|e| invalid(format!("the filter is not a request filter: {e}")))
}

impl BrowserEngine {
    /// Runs `write` on the request `request` of the coordination space `space`, as the repository
    /// named `repository`, on the person's device the browser is.
    fn request_write(
        &self,
        space: String,
        repository: String,
        request: String,
        write: RequestWrite,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let detail = request_write(engine, space, &repository, &request, write)
                .await
                .map_err(|r| js(&r))?;
            Ok(js(&detail))
        })
    }

    /// Runs `write` on the entry `key` of the coordination space `space`, as a person's device.
    fn write(&self, space: String, key: String, write: BoardWrite) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let relay = inner.relay();
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let entry = board_write(engine, space, &key, write, relay.as_deref())
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(js(&entry))
        })
    }
}

/// The space id `text` names; a missing or malformed one is `invalid`, as a malformed filter is.
fn space_id(text: Option<String>) -> Result<SpaceId, JsValue> {
    let text_of = |text: &Option<String>| match text {
        Some(text) => format!("{text:?}"),
        None => "the value".to_owned(),
    };
    text.clone().and_then(|t| t.parse().ok()).ok_or_else(|| {
        rejected(Failure {
            kind: "invalid",
            message: format!(
                "{} is no space id: give its 32 lowercase hex digits",
                text_of(&text)
            ),
            code: None,
        })
    })
}

#[wasm_bindgen]
impl BrowserEngine {
    /// `{ invitation, fingerprint, words }`, for `nxs member add <invitation> --role app
    /// --fingerprint <fingerprint>` on the person's device; `words` is the same fingerprint as its
    /// 32 words, which `invitationFingerprint` gives on the device that scans the invitation
    /// (NXS-685). For a database waiting to be paired it is its own fingerprint, over its member,
    /// not the account's that `fingerprintWords()` gives once it is paired.
    #[wasm_bindgen(
        unchecked_return_type = "{ invitation: string; fingerprint: string; words: string[] }"
    )]
    pub fn invitation(&self) -> JsValue {
        #[derive(Serialize)]
        struct Shown<'a> {
            invitation: &'a str,
            fingerprint: &'a str,
            words: &'a [String],
        }
        js(&Shown {
            invitation: &self.inner.invited.invitation,
            fingerprint: &self.inner.invited.fingerprint,
            words: &self.inner.invited.words,
        })
    }

    /// One sync through the relay `relayUrl`, with a token from `relayToken()` per connection:
    /// of the space `spaceId`, resolved once its membership arrived and it is caught up, or,
    /// without `spaceId`, of every space the database holds, resolved once each is caught up.
    /// `onStatus(status)`, when given, is called after each turn a space is not caught up yet,
    /// with what the sync waits on. It does not wait for the member's own changes to reach the
    /// relay: `syncState()` counts them as `unconfirmed`.
    pub fn sync(
        &self,
        #[wasm_bindgen(unchecked_param_type = "SyncOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = match field(&options, "spaceId")? {
                space if space.is_undefined() || space.is_null() => None,
                space => Some(space_id(space.as_string())?),
            };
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

    /// Drops the relay connection, or the attempt in progress, and connects at once (NXS-667),
    /// for a page whose tab became visible again or was restored, or whose network returned: a
    /// connection that died without a close goes unnoticed for a while otherwise. The database
    /// stays open, and a running `sync` keeps waiting on the new connection; a `sync` that holds
    /// the engine for a turn finishes its turn first. Before the first `sync` it connects nothing,
    /// since the first `sync` connects. Calls at once reconnect one after another. A closed engine
    /// rejects.
    pub fn reconnect(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            engine.reconnect().await;
            Ok(JsValue::UNDEFINED)
        })
    }

    /// `{ connection, unconfirmed, error }` of the whole database (NXS-667): the relay
    /// connection, the member's own changes the relay has not confirmed, and the SDK's sync error.
    /// `sync` does not wait for the member's own changes: `unconfirmed` says whether they reached
    /// the relay. A closed engine rejects.
    #[wasm_bindgen(js_name = syncState, unchecked_return_type = "Promise<SyncState>")]
    pub fn sync_state(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let guard = inner.engine.lock().await;
            let engine = guard.as_ref().ok_or_else(closed)?;
            Ok(js(&SyncStateShown::from(engine.sync_state())))
        })
    }

    /// The tickets of the space `spaceId`, any space the database holds: `{ projects: [{ ...epic,
    /// tickets }], unassigned }`, each ticket, and each project's epic, a `TicketItem` with the
    /// fields manufakt.io's board shows; empty while the database holds none of the space. The
    /// projects, each project's tickets and the
    /// unassigned ones are in the `next` order, as `nxs ticket list --sort rank` gives it (status,
    /// claimed work first; the goal in focus; priority, an unset one after P4; type; due date;
    /// key), and each ticket's `rank` is its position in that order across the space, 0 first.
    #[wasm_bindgen(unchecked_return_type = "Promise<Board>")]
    pub fn tickets(&self, space: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            Ok(js(&inner.board(space).await?))
        })
    }

    /// The spaces the database holds that a page reads: `[{ spaceId, relayUrl, kind, name, host,
    /// org, repo }]`, in the order of their ids, without the member's own account space.
    /// `relayUrl` is the relay URL the page last gave `sync`, without the token, `null` before a
    /// sync; `kind` the space's kind and `name` a repository space's name, each `null` when not
    /// known; `host`, `org` and `repo` a repository space's origin, all three `null` without one.
    #[wasm_bindgen(unchecked_return_type = "Promise<HeldSpace[]>")]
    pub fn spaces(&self) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move { Ok(js(&inner.spaces().await?)) })
    }

    /// The owner's board of the coordination space `spaceId` (NXS-651; RFC 0014, "The browser
    /// package"): the entries `filter` names, `{ held?, repository?, all? }` as the flags of
    /// `nxs needs-owner list`, by default the open entries with the owner's turn, in the board's
    /// order; none for a space that is no coordination space.
    #[wasm_bindgen(unchecked_return_type = "Promise<BoardEntry[]>")]
    pub fn board(
        &self,
        space: String,
        #[wasm_bindgen(unchecked_optional_param_type = "BoardFilter")] filter: Option<
            js_sys::Object,
        >,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let filter = board_query(filter.as_ref())?;
            let relay = inner.relay();
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let entries = board_of(engine, space, &filter, relay.as_deref())
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(js(&entries))
        })
    }

    /// The entry `key` of the board of `spaceId`, with its thread and its check, or `null`.
    #[wasm_bindgen(js_name = boardEntry, unchecked_return_type = "Promise<BoardEntry | null>")]
    pub fn board_entry(&self, space: String, key: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let relay = inner.relay();
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let entry = board_entry_of(engine, space, &key, relay.as_deref())
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(js(&entry))
        })
    }

    /// The open entries of the board of `spaceId` that name the ticket `ticket` of the
    /// repository named `repository`, in the board's order, for a ticket card.
    #[wasm_bindgen(js_name = boardForTicket, unchecked_return_type = "Promise<BoardEntry[]>")]
    pub fn board_for_ticket(&self, space: String, repository: String, ticket: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let relay = inner.relay();
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let entries =
                board_for_ticket_of(engine, space, &repository, &ticket, relay.as_deref())
                    .await
                    .map_err(|e| rejected(failure(&e)))?;
            Ok(js(&entries))
        })
    }

    /// Marks the open entry `key` done, with `comment` in its thread.
    #[wasm_bindgen(js_name = boardDone, unchecked_return_type = "Promise<BoardEntry>")]
    pub fn board_done(&self, space: String, key: String, comment: Option<String>) -> Promise {
        self.write(space, key, BoardWrite::Done { comment })
    }

    /// Replies `body` to the entry `key`, which gives the turn to pm.
    #[wasm_bindgen(js_name = boardReply, unchecked_return_type = "Promise<BoardEntry>")]
    pub fn board_reply(&self, space: String, key: String, body: String) -> Promise {
        self.write(space, key, BoardWrite::Reply { body })
    }

    /// Gives the entry `key` the priority `priority`, 0 to 4, for `reason`.
    #[wasm_bindgen(js_name = boardPriority, unchecked_return_type = "Promise<BoardEntry>")]
    pub fn board_priority(
        &self,
        space: String,
        key: String,
        priority: f64,
        reason: Option<String>,
    ) -> Promise {
        if priority.fract() != 0.0 || !(0.0..=4.0).contains(&priority) {
            let refused = rejected(board_refusal(
                "priority_invalid",
                format!("{priority} is not a priority: give 0 to 4"),
            ));
            return Promise::reject(&refused);
        }
        let priority = priority as i64;
        self.write(space, key, BoardWrite::Priority { priority, reason })
    }

    /// Opens the done entry `key` again, for `reason`.
    #[wasm_bindgen(js_name = boardReopen, unchecked_return_type = "Promise<BoardEntry>")]
    pub fn board_reopen(&self, space: String, key: String, reason: String) -> Promise {
        self.write(space, key, BoardWrite::Reopen { reason })
    }

    /// Closes the open entry `key`, for `reason`.
    #[wasm_bindgen(js_name = boardClose, unchecked_return_type = "Promise<BoardEntry>")]
    pub fn board_close(&self, space: String, key: String, reason: String) -> Promise {
        self.write(space, key, BoardWrite::Close { reason })
    }

    /// The requests of the coordination space `spaceId` as the repository named `repository`
    /// sees it (NXS-676; RFC 0009): `filter`, `{ direction?, status?, all? }` as the flags of
    /// `nxs request list`, by default the repository's requests both ways that are `open` or
    /// `accepted`, those that serve a goal in focus first, then the oldest; none for a space that
    /// is no coordination space.
    #[wasm_bindgen(unchecked_return_type = "Promise<Request[]>")]
    pub fn requests(
        &self,
        space: String,
        repository: String,
        #[wasm_bindgen(unchecked_optional_param_type = "RequestFilter")] filter: Option<
            js_sys::Object,
        >,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let filter = request_query(filter.as_ref())?;
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let listed = requests_of(engine, space, &repository, &filter)
                .await
                .map_err(|r| js(&r))?;
            Ok(js(&listed))
        })
    }

    /// The request `request`, by key or object id, of the coordination space `spaceId`, with its
    /// body, thread and tickets, as the repository named `repository` sees it; `null` for one the
    /// space does not hold and for a space that is no coordination space.
    #[wasm_bindgen(unchecked_return_type = "Promise<RequestDetail | null>")]
    pub fn request(&self, space: String, repository: String, request: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let shown = request_of(engine, space, &repository, &request)
                .await
                .map_err(|r| js(&r))?;
            Ok(js(&shown))
        })
    }

    /// Accepts the open request `request` as the repository named `repository`, which it is
    /// addressed to, with `comment` in its thread.
    #[wasm_bindgen(js_name = requestAccept, unchecked_return_type = "Promise<RequestDetail>")]
    pub fn request_accept(
        &self,
        space: String,
        repository: String,
        request: String,
        comment: Option<String>,
    ) -> Promise {
        self.request_write(space, repository, request, RequestWrite::Accept { comment })
    }

    /// Declines the open or accepted request `request` as the repository named `repository`,
    /// which it is addressed to; `reason` is required.
    #[wasm_bindgen(js_name = requestDecline, unchecked_return_type = "Promise<RequestDetail>")]
    pub fn request_decline(
        &self,
        space: String,
        repository: String,
        request: String,
        reason: String,
    ) -> Promise {
        self.request_write(space, repository, request, RequestWrite::Decline { reason })
    }

    /// Marks the accepted request `request` done as the repository named `repository`, which it
    /// is addressed to, with `comment` in its thread.
    #[wasm_bindgen(js_name = requestDone, unchecked_return_type = "Promise<RequestDetail>")]
    pub fn request_done(
        &self,
        space: String,
        repository: String,
        request: String,
        comment: Option<String>,
    ) -> Promise {
        self.request_write(space, repository, request, RequestWrite::Done { comment })
    }

    /// Opens the declined or done request `request` again as the repository named `repository`,
    /// which asked it; `reason` is required.
    #[wasm_bindgen(js_name = requestReopen, unchecked_return_type = "Promise<RequestDetail>")]
    pub fn request_reopen(
        &self,
        space: String,
        repository: String,
        request: String,
        reason: String,
    ) -> Promise {
        self.request_write(space, repository, request, RequestWrite::Reopen { reason })
    }

    /// Writes the comment `body` into the thread of the request `request`, as the repository
    /// named `repository`.
    #[wasm_bindgen(js_name = requestComment, unchecked_return_type = "Promise<RequestDetail>")]
    pub fn request_comment(
        &self,
        space: String,
        repository: String,
        request: String,
        body: String,
    ) -> Promise {
        self.request_write(space, repository, request, RequestWrite::Comment { body })
    }

    /// The repository records of the coordination space `spaceId`, each `{ name, space, left,
    /// ticketLink }`, as `nxs repository list`; none for a space that is no coordination space.
    #[wasm_bindgen(unchecked_return_type = "Promise<Repository[]>")]
    pub fn repositories(&self, space: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let mut guard = inner.engine.lock().await;
            let engine = guard.as_mut().ok_or_else(closed)?;
            let listed = repositories_of(engine, space)
                .await
                .map_err(|e| rejected(failure(&e)))?;
            Ok(js(&listed))
        })
    }

    /// Calls `listener(spaceId, changed)` after each sync, once per space whose data it changed,
    /// `changed` naming what did; returns the function that unsubscribes it.
    #[wasm_bindgen(js_name = onChange)]
    pub fn on_change(
        &self,
        #[wasm_bindgen(unchecked_param_type = "(spaceId: string, changed: Change[]) => void")]
        listener: Function,
    ) -> Function {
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

    /// Every part of the space's factory space, without its text (RFC 0013, "The browser
    /// package"); empty while the database holds no factory space for it.
    #[wasm_bindgen(js_name = factoryParts, unchecked_return_type = "Promise<FactoryPart[]>")]
    pub fn factory_parts(&self, space: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| factory_parts(e, space).await)
                .await
        })
    }

    /// The part `target` with its text, as it stands or at the version `at`; `null` when the
    /// space holds no such part, or no change reaches `at`.
    #[wasm_bindgen(js_name = factoryPart, unchecked_return_type = "Promise<FactoryPart | null>")]
    pub fn factory_part(&self, space: String, target: String, at: Option<String>) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| {
                    factory_part(e, space, &target, at.as_deref()).await
                })
                .await
        })
    }

    /// The changes of the part `target`, newest first.
    #[wasm_bindgen(js_name = factoryHistory, unchecked_return_type = "Promise<FactoryChange[]>")]
    pub fn factory_history(&self, space: String, target: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| factory_history(e, space, &target).await)
                .await
        })
    }

    /// The proposals of the space, in the status `status`, newest first, without text and diff.
    #[wasm_bindgen(
        js_name = factoryProposals,
        unchecked_return_type = "Promise<FactoryProposal[]>"
    )]
    pub fn factory_proposals(
        &self,
        space: String,
        #[wasm_bindgen(unchecked_optional_param_type = "ProposalStatus")] status: Option<String>,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| {
                    factory_proposals(e, space, status.as_deref()).await
                })
                .await
        })
    }

    /// The proposal `key` with its text and its diff against the text as it stands; `null` when
    /// the space holds none.
    #[wasm_bindgen(
        js_name = factoryProposal,
        unchecked_return_type = "Promise<FactoryProposal | null>"
    )]
    pub fn factory_proposal(&self, space: String, key: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| factory_proposal(e, space, &key).await)
                .await
        })
    }

    /// Accepts the open proposal `key`, merging it into its part on this person's device (RFC
    /// 0013, "The browser package", **Writes.**); answers the accepted proposal. Rejects with
    /// `conflict`, naming the blocks, when the merge collides, and changes nothing.
    #[wasm_bindgen(js_name = factoryAccept, unchecked_return_type = "Promise<FactoryProposal>")]
    pub fn factory_accept(&self, space: String, key: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| factory_accept(e, space, &key).await)
                .await
        })
    }

    /// Declines the open proposal `key` with the reason `why`; answers the declined proposal.
    #[wasm_bindgen(js_name = factoryDecline, unchecked_return_type = "Promise<FactoryProposal>")]
    pub fn factory_decline(&self, space: String, key: String, why: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| factory_decline(e, space, &key, &why).await)
                .await
        })
    }

    /// Writes `markdown`, the whole new text, into the part `target` with the reason `why`, as
    /// anchored edits with its change record; answers the part with its new text. With
    /// `options.baseVersion`, the version the page's text was written against, a part at another
    /// version now, or one with no text, is not written: the call rejects with
    /// `factory-version-moved` and the `currentVersion` (NXS-693).
    #[wasm_bindgen(js_name = factoryEdit, unchecked_return_type = "Promise<FactoryPart>")]
    pub fn factory_edit(
        &self,
        space: String,
        target: String,
        markdown: String,
        why: String,
        #[wasm_bindgen(unchecked_optional_param_type = "FactoryEditOptions")] options: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let base = base_version(&options)?;
            inner
                .read(async move |e: &mut Engine| {
                    factory_edit(e, space, &target, &markdown, &why, base.as_deref()).await
                })
                .await
        })
    }

    /// Installs the shipped defaults into the space's factory space, as `nxs factory install`
    /// without `--update` does; answers each shipped part with its state.
    #[wasm_bindgen(js_name = factoryInstall, unchecked_return_type = "Promise<FactoryInstall>")]
    pub fn factory_install(&self, space: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| factory_install(e, space).await)
                .await
        })
    }

    /// The goals of the space, in focus first (RFC 0013, "The browser package"); empty for a
    /// space that holds none.
    #[wasm_bindgen(unchecked_return_type = "Promise<Goal[]>")]
    pub fn goals(&self, space: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| goals(e, space).await)
                .await
        })
    }

    /// The goal `key`, by key or object id; `null` when the space holds none.
    #[wasm_bindgen(unchecked_return_type = "Promise<Goal | null>")]
    pub fn goal(&self, space: String, key: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| goal(e, space, &key).await)
                .await
        })
    }

    /// The index lines of the space's decisions `filter` selects, oldest first.
    #[wasm_bindgen(unchecked_return_type = "Promise<DecisionItem[]>")]
    pub fn decisions(
        &self,
        space: String,
        #[wasm_bindgen(unchecked_optional_param_type = "DecisionsFilter")] filter: JsValue,
    ) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            let filter = filter_of(&filter)?;
            inner
                .read(async move |e: &mut Engine| decisions(e, space, filter).await)
                .await
        })
    }

    /// The decision `handle`, by handle or object id, in full; `null` when the space holds none.
    #[wasm_bindgen(unchecked_return_type = "Promise<Decision | null>")]
    pub fn decision(&self, space: String, handle: String) -> Promise {
        let inner = Rc::clone(&self.inner);
        future_to_promise(async move {
            let space = space_id(Some(space))?;
            inner
                .read(async move |e: &mut Engine| decision(e, space, &handle).await)
                .await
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
            inner.codes.borrow_mut().clear();
            inner.request.borrow_mut().take();
            Ok(JsValue::UNDEFINED)
        })
    }
}

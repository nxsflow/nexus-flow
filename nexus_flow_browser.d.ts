/* tslint:disable */
/* eslint-disable */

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
export interface Project {
    id: string;
    key: string;
    title: string;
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
}

/** Who holds a ticket or wrote a note, by name; never a member id or an account fingerprint. */
export interface Person {
    kind: "member" | "person" | "text";
    /** A member's tag, such as `ka`, or the text v1 kept; null for a person, and for a member with no tag or no longer one of the space. */
    name: string | null;
    /** The member's role, such as `coder`; `owner` for the owner's account. */
    role: string | null;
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

/** A space `spaces()` lists (NXS-522, NXS-551). */
export interface HeldSpace {
    spaceId: string;
    /** The relay URL the page last gave `sync`, without the token; null before a sync. */
    relayUrl: string | null;
    /** The space's kind, as its marker names it; null when it is not known. */
    kind: "repository" | "coordination" | "ad-hoc" | null;
    /**
     * A repository space's name, as a coordination space the database holds records it; null for
     * every other space, and for a repository space no held coordination space names.
     */
    name: string | null;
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
    /** Called after each turn the space is not caught up yet, with what the sync waits on. */
    onStatus?: (status: SyncStatus) => void;
}



/** The options of `handOver`: the run's values from the connect URL's fragment (NXS-564). */
export interface HandOverOptions {
    /** The loopback's port. */
    port: number;
    /** The run's state. */
    state: string;
    /** The run's key, base64url; used for the signature only, and kept nowhere. */
    mac: string;
}

/** The loopback's answer to the hand-off, once the pairing ended. */
export interface HandOverAnswer {
    /** 200 when nxs paired the browser, 400 when it refused the message, 502 when the pairing failed. */
    status: number;
    /** What happened, for a person. */
    text: string;
}



/** The relay a pairing call reaches, as `sync` takes it (NXS-535). */
export interface PairingRelay {
    relayUrl: string;
    /** Called before each connection; its token goes into the relay URL as `access_token`. */
    relayToken: () => Promise<string>;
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



/**
 * A member database, in memory or on OPFS, open in this worker.
 */
export class BrowserEngine {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Closes the database. One in memory takes its keys and data with it; a persistent one keeps
     * them, and its storage is free for the next open.
     */
    close(): Promise<any>;
    /**
     * Whether every word is this database's account fingerprint word at its position, counted
     * from 1, ignoring case and the spaces around it: the check on the device the person already
     * uses, after another device paired into the account (NXS-540). The positions come from the
     * other device, drawn at random for this check. Resolves with `false` while the database
     * holds no account. Fewer than three words, a position given twice, one outside 1 to 32, or
     * anything but a list of `{ position, word }` rejects with `invalid`; the answer never says
     * which word did not match.
     */
    fingerprintWordsMatch(words: FingerprintWord[]): Promise<boolean>;
    /**
     * The fingerprint of this database's account as its 32 words, in order (NXS-540); `null`
     * while a database opened for pairing waits to be paired.
     */
    fingerprintWords(): Promise<string[] | null>;
    /**
     * Hands this database's invitation to `nxs` on the loopback, signed under the run's `mac`,
     * and resolves with the loopback's answer once the pairing ended. Rejects with
     * `loopback-blocked` when the browser blocked the request or the person denied the
     * permission, and with `invalid` for a `mac` that is no key.
     */
    handOver(options: HandOverOptions): Promise<HandOverAnswer>;
    /**
     * The identity of the account this database is a device of, 64 lowercase hex digits, the
     * same on every device of the account; `null` while a database opened for pairing waits to
     * be paired.
     */
    identity(): Promise<string | null>;
    /**
     * `{ invitation, fingerprint }`, for `nxs member add <invitation> --role app --fingerprint
     * <fingerprint>` on the person's device.
     */
    invitation(): any;
    /**
     * Calls `listener(spaceId)` after each sync, once per space whose board it changed; returns
     * the function that unsubscribes it.
     */
    onChange(listener: Function): Function;
    /**
     * Pairs the device whose invitation is `invitation`, which waits for an answer from this
     * database's account, and sends it the answer through the relay; resolves with its member
     * id, 64 hex digits. It works on the account's own database, the one `openPersistent` opens. NoCentralDB adds it as admin wherever this device is admin. A device
     * that no longer waits rejects with `pairing-expired`, a text that is no invitation with
     * `invalid`, and a database that holds no account key with `not-allowed`.
     */
    pairThroughRelay(options: PairThroughRelayOptions): Promise<string>;
    /**
     * Follows this database's account's pairing mailbox until `close()`: resolves with the
     * handle whose `open()` lists the requests that arrived. A database that holds no account
     * key, such as one waiting to be paired, rejects with `not-allowed`.
     */
    pairingRequests(options: PairingRelay): Promise<PairingRequests>;
    /**
     * The recovery code of the account this database created, while the person has not
     * confirmed they stored it; `null` after, and for a database opened for pairing.
     */
    recoveryCode(): Promise<RecoveryCode | null>;
    /**
     * Asks the account `identity` to pair this database, opened for pairing, by two typed
     * words: resolves with the request, whose 32 `words` the page shows. It rejects as
     * `waitForPairing` does.
     */
    requestPairing(options: PairingOptions): Promise<PairingRequest>;
    /**
     * The spaces the database holds that a page reads: `[{ spaceId, relayUrl, kind, name }]`, in
     * the order of their ids, without the member's own account space. `relayUrl` is the relay
     * URL the page last gave `sync`, without the token, `null` before a sync; `kind` the space's
     * kind and `name` a repository space's name, each `null` when not known.
     */
    spaces(): Promise<HeldSpace[]>;
    /**
     * One sync through the relay `relayUrl`, with a token from `relayToken()` per connection:
     * of the space `spaceId`, resolved once its membership arrived and it is caught up, or,
     * without `spaceId`, of every space the database holds, resolved once each is caught up.
     * `onStatus(status)`, when given, is called after each turn a space is not caught up yet,
     * with what the sync waits on.
     */
    sync(options: SyncOptions): Promise<any>;
    /**
     * The tickets of the space `spaceId`, any space the database holds: `{ projects: [{ id,
     * key, title, tickets }], unassigned }`, each ticket a `TicketItem` with the fields
     * manufakt.io's board shows; empty while the database holds none of the space. The projects, each project's tickets and the
     * unassigned ones are in the `next` order, as `nxs ticket list --sort rank` gives it (status,
     * claimed work first; the goal in focus; priority, an unset one after P4; type; due date;
     * key), and each ticket's `rank` is its position in that order across the space, 0 first.
     */
    tickets(space: string): Promise<Board>;
    /**
     * Tells the relay that this database, opened for pairing, waits for an answer from the
     * account `identity`; resolves with the wait. A second wait or request while one is open
     * rejects with `not-allowed`, an identity that is not 64 hex digits with `invalid`, and a
     * relay that holds no mailbox for the account with `no-mailbox`.
     */
    waitForPairing(options: PairingOptions): Promise<PairingWait>;
}

/**
 * One open pairing request, as a device of the account shows it.
 */
export class IncomingPairingRequest {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Accepts the request with the two words the person typed, in the order of `challenge`, and
     * pairs the requesting member into the account. A word that does not match rejects with
     * `invalid` and leaves the request open; a request no longer open with `pairing-expired`.
     */
    accept(words: [string, string]): Promise<void>;
    /**
     * Declines the request, which tells the requesting side.
     */
    decline(): Promise<void>;
    /**
     * The two positions, counted from 1 and in order, whose words the person types.
     */
    readonly challenge: [number, number];
    /**
     * The requesting member's fingerprint as 60 digits, for the person to compare; never its
     * words, which the person types from the requesting side's screen.
     */
    readonly fingerprint: string;
    /**
     * `device` for a new device of the person, `agent` for a pm session.
     */
    readonly kind: string;
    /**
     * The requesting member's id, 64 hex digits.
     */
    readonly memberId: string;
    /**
     * When the relay took the request.
     */
    readonly postedAt: string;
    /**
     * When the request lapses.
     */
    readonly until: string;
}

/**
 * A database's open request to an account, by two typed words, from `requestPairing`.
 */
export class PairingRequest {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Resolves once a device of the account accepted, and the database is a device of that
     * account; rejects with `pairing-declined` when it declined, `pairing-expired` when the
     * request lapsed or was withdrawn.
     */
    completed(): Promise<void>;
    /**
     * Deletes the request at the relay: the account's devices stop showing it, and
     * `completed()` rejects with `pairing-expired`.
     */
    withdraw(): Promise<void>;
    /**
     * The request's fingerprint as 60 digits in twelve blocks of five, as the accepting device
     * shows it.
     */
    readonly fingerprint: string;
    /**
     * When the relay lets the request lapse: 10 minutes after it took it.
     */
    readonly until: string;
    /**
     * The request's 32 words, in order: the page shows them in eight blocks of four, and the
     * person types the two a device of the account asks for.
     */
    readonly words: string[];
}

/**
 * The account's pairing mailbox, followed until `close()`, from `pairingRequests`.
 */
export class PairingRequests {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Stops following the mailbox.
     */
    close(): void;
    /**
     * The open requests that arrived, oldest first, each with two positions picked anew; a
     * request is accepted through the object of the list that asked for its words.
     */
    open(): Promise<IncomingPairingRequest[]>;
}

/**
 * A database's open wait for an answer from an account, from `waitForPairing`.
 */
export class PairingWait {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Resolves once a device of the account paired the database, which is then a device of that
     * account; rejects with `pairing-expired` once the wait lapsed or was withdrawn.
     */
    completed(): Promise<void>;
    /**
     * Deletes the wait at the relay at once: `completed()` rejects with `pairing-expired`, and a
     * new `waitForPairing` on the database works right away. A wait no longer open rejects with
     * `pairing-expired`.
     */
    withdraw(): Promise<void>;
    /**
     * The invitation of the waiting database, to hand to the device of the account that pairs
     * it: the same as `engine.invitation().invitation`.
     */
    readonly invitation: string;
    /**
     * When the relay lets the wait lapse: 10 minutes after it took it.
     */
    readonly until: string;
}

/**
 * The account's recovery code, from `recoveryCode`, which the engine holds until `close()`.
 */
export class RecoveryCode {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Confirms that the person stored the code, with the two words typed back in the order of
     * `challenge`; letter case and spacing do not matter. When both match, the database forgets
     * the code, and `recoveryCode()` resolves with `null` from then on. A word that does not
     * match rejects with `invalid`, and the database keeps the code.
     */
    confirm(words: [string, string]): Promise<void>;
    /**
     * The two positions, counted from 1 and in order, whose words the person types back to
     * `confirm`. They stay the same for this code; the next `recoveryCode()` picks new ones. None
     * after `close()`.
     */
    readonly challenge: [number, number];
    /**
     * The twelve words, in order, for the person to write down or keep in a password manager;
     * none after `close()`.
     */
    readonly words: string[];
}

/**
 * What this browser holds under the name `name` (NXS-586), so that a page chooses its opener
 * before it opens: `null` where no database was opened under it, `"account"` for one that
 * created or recovered its account, `"paired"` or `"waiting"` for one opened for pairing, also
 * while an engine of this worker holds it open. It creates nothing and changes nothing. Rejects with `storage-unavailable` or `storage-failed` as
 * an open would.
 */
export function exists(name: string): Promise<DatabaseKind | null>;

/**
 * Opens the database `name` in this browser for pairing (NXS-535): on OPFS, with its keys in
 * IndexedDB, as `openPersistent` does. Under a name not opened before it makes a new database,
 * which draws a member key and holds no account until a device of the person's account paired
 * it. A pairing database opened before is reopened as it is (NXS-586): the same member, still
 * waiting or with the account it was paired into; `openPersistent(name)` reopens it the same way
 * (NXS-579). A database that created or recovered its account rejects with `not-for-pairing`,
 * and nothing in it changes. One tab of the origin at a time.
 */
export function openForPairing(name: string): Promise<BrowserEngine>;

/**
 * Opens a member database in memory with a fresh identity, whose keys stay in memory only.
 */
export function openInMemory(): Promise<BrowserEngine>;

/**
 * Opens the member database `name` in this browser (NXS-522): on OPFS, with its keys in
 * IndexedDB, so a reload opens the same member with the spaces and tickets it holds, and needs
 * no new pairing; a name not opened before is a new database that creates an account, whose
 * first device the browser is. It reopens a database of either kind (NXS-579): one it made, and
 * one `openForPairing` made, paired or still waiting, which creates no account space of its
 * own. One tab of the origin at a time. Rejects with `storage-unavailable`, `storage-failed` or
 * `storage-lost`, and never falls back to memory.
 */
export function openPersistent(name: string): Promise<BrowserEngine>;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_browserengine_free: (a: number, b: number) => void;
    readonly __wbg_incomingpairingrequest_free: (a: number, b: number) => void;
    readonly __wbg_pairingrequest_free: (a: number, b: number) => void;
    readonly __wbg_pairingrequests_free: (a: number, b: number) => void;
    readonly __wbg_pairingwait_free: (a: number, b: number) => void;
    readonly __wbg_recoverycode_free: (a: number, b: number) => void;
    readonly browserengine_close: (a: number) => any;
    readonly browserengine_fingerprintWords: (a: number) => any;
    readonly browserengine_fingerprintWordsMatch: (a: number, b: any) => any;
    readonly browserengine_handOver: (a: number, b: any) => any;
    readonly browserengine_identity: (a: number) => any;
    readonly browserengine_invitation: (a: number) => any;
    readonly browserengine_onChange: (a: number, b: any) => any;
    readonly browserengine_pairThroughRelay: (a: number, b: any) => any;
    readonly browserengine_pairingRequests: (a: number, b: any) => any;
    readonly browserengine_recoveryCode: (a: number) => any;
    readonly browserengine_requestPairing: (a: number, b: any) => any;
    readonly browserengine_spaces: (a: number) => any;
    readonly browserengine_sync: (a: number, b: any) => any;
    readonly browserengine_tickets: (a: number, b: number, c: number) => any;
    readonly browserengine_waitForPairing: (a: number, b: any) => any;
    readonly exists: (a: number, b: number) => any;
    readonly incomingpairingrequest_accept: (a: number, b: any) => any;
    readonly incomingpairingrequest_challenge: (a: number) => any;
    readonly incomingpairingrequest_decline: (a: number) => any;
    readonly incomingpairingrequest_fingerprint: (a: number) => [number, number];
    readonly incomingpairingrequest_kind: (a: number) => [number, number];
    readonly incomingpairingrequest_memberId: (a: number) => [number, number];
    readonly incomingpairingrequest_postedAt: (a: number) => [number, number];
    readonly incomingpairingrequest_until: (a: number) => [number, number];
    readonly openForPairing: (a: number, b: number) => any;
    readonly openInMemory: () => any;
    readonly openPersistent: (a: number, b: number) => any;
    readonly pairingrequest_completed: (a: number) => any;
    readonly pairingrequest_fingerprint: (a: number) => [number, number];
    readonly pairingrequest_until: (a: number) => [number, number];
    readonly pairingrequest_withdraw: (a: number) => any;
    readonly pairingrequest_words: (a: number) => any;
    readonly pairingrequests_close: (a: number) => void;
    readonly pairingrequests_open: (a: number) => any;
    readonly pairingwait_completed: (a: number) => any;
    readonly pairingwait_invitation: (a: number) => [number, number];
    readonly pairingwait_until: (a: number) => [number, number];
    readonly pairingwait_withdraw: (a: number) => any;
    readonly recoverycode_challenge: (a: number) => any;
    readonly recoverycode_confirm: (a: number, b: any) => any;
    readonly recoverycode_words: (a: number) => any;
    readonly rust_sqlite_wasm_host_sleep: (a: bigint, b: number) => void;
    readonly rust_sqlite_wasm_abort: () => void;
    readonly rust_sqlite_wasm_assert_fail: (a: number, b: number, c: number, d: number) => void;
    readonly rust_sqlite_wasm_calloc: (a: number, b: number) => number;
    readonly rust_sqlite_wasm_free: (a: number) => void;
    readonly rust_sqlite_wasm_getentropy: (a: number, b: number) => number;
    readonly rust_sqlite_wasm_host_epoch_timestamp_in_ms: (a: number) => number;
    readonly rust_sqlite_wasm_host_fill_entropy: (a: number, b: number) => number;
    readonly rust_sqlite_wasm_host_localtime: (a: bigint, b: number) => number;
    readonly rust_sqlite_wasm_host_random: (a: number, b: number) => number;
    readonly rust_sqlite_wasm_localtime: (a: number) => number;
    readonly rust_sqlite_wasm_malloc: (a: number) => number;
    readonly rust_sqlite_wasm_realloc: (a: number, b: number) => number;
    readonly sqlite3_os_end: () => number;
    readonly sqlite3_os_init: () => number;
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined_______true_: (a: number, b: number, c: any, d: any) => void;
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_a92686c0eb73a5bf___JsError___true_: (a: number, b: number, c: any) => [number, number];
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true_: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true__44: (a: number, b: number, c: any) => void;
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke_______true_: (a: number, b: number) => void;
    readonly __wbindgen_malloc: (a: number, b: number) => number;
    readonly __wbindgen_realloc: (a: number, b: number, c: number, d: number) => number;
    readonly __wbindgen_free: (a: number, b: number, c: number) => void;
    readonly __wbindgen_exn_store: (a: number) => void;
    readonly __externref_table_alloc: () => number;
    readonly __wbindgen_externrefs: WebAssembly.Table;
    readonly __wbindgen_destroy_closure: (a: number, b: number) => void;
    readonly __externref_table_dealloc: (a: number) => void;
    readonly __wbindgen_start: () => void;
}

export type SyncInitInput = BufferSource | WebAssembly.Module;

/**
 * Instantiates the given `module`, which can either be bytes or
 * a precompiled `WebAssembly.Module`.
 *
 * @param {{ module: SyncInitInput }} module - Passing `SyncInitInput` directly is deprecated.
 *
 * @returns {InitOutput}
 */
export function initSync(module: { module: SyncInitInput } | SyncInitInput): InitOutput;

/**
 * If `module_or_path` is {RequestInfo} or {URL}, makes a request and
 * for everything else, calls `WebAssembly.instantiate` directly.
 *
 * @param {{ module_or_path: InitInput | Promise<InitInput> }} module_or_path - Passing `InitInput` directly is deprecated.
 *
 * @returns {Promise<InitOutput>}
 */
export default function __wbg_init (module_or_path?: { module_or_path: InitInput | Promise<InitInput> } | InitInput | Promise<InitInput>): Promise<InitOutput>;

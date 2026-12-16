/* tslint:disable */
/* eslint-disable */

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

/** What `tickets()` answers: the epics as projects, each with its tickets, and the tickets of no listed epic. */
export interface Board {
    projects: Project[];
    unassigned: TicketItem[];
}

/** An epic, with its child tickets. */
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

/** A space `spaces()` lists (NXS-522). */
export interface HeldSpace {
    spaceId: string;
    /** The relay URL the page last gave `sync`, without the token; null before a sync. */
    relayUrl: string | null;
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
     * `{ invitation, fingerprint }`, for `nxs member add <invitation> --role app --fingerprint
     * <fingerprint>` on the person's device.
     */
    invitation(): any;
    /**
     * Calls `listener(spaceId)` after each sync that changed what `tickets()` answers; returns
     * the function that unsubscribes it.
     */
    onChange(listener: Function): Function;
    /**
     * The spaces the database holds that a page reads: `[{ spaceId, relayUrl }]`, in the order
     * of their ids, without the member's own account space. `relayUrl` is the relay URL the page
     * last gave `sync`, without the token; `null` before a sync.
     */
    spaces(): Promise<HeldSpace[]>;
    /**
     * One sync of the space `spaceId` through the relay `relayUrl`, with a token from
     * `relayToken()` per connection: resolves once the membership arrived and the space is
     * caught up. `onStatus(status)`, when given, is called after each turn the space is not
     * caught up yet, with what the sync waits on.
     */
    sync(options: SyncOptions): Promise<any>;
    /**
     * The tickets of the space `spaceId`: `{ projects: [{ id, key, title, tickets }],
     * unassigned }`, each ticket a `TicketItem` with the fields manufakt.io's board shows;
     * empty before a sync caught up with it.
     */
    tickets(space: string): Promise<Board>;
}

/**
 * Opens a member database in memory with a fresh identity, whose keys stay in memory only.
 */
export function openInMemory(): Promise<BrowserEngine>;

/**
 * Opens the member database `name` in this browser (NXS-522): on OPFS, with its keys in
 * IndexedDB, so a reload opens the same member with the spaces and tickets it holds, and needs
 * no new pairing; a name not opened before is a new database with a fresh identity. One tab of
 * the origin at a time. Rejects with `storage-unavailable`, `storage-failed` or `storage-lost`,
 * and never falls back to memory.
 */
export function openPersistent(name: string): Promise<BrowserEngine>;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_browserengine_free: (a: number, b: number) => void;
    readonly browserengine_close: (a: number) => any;
    readonly browserengine_invitation: (a: number) => any;
    readonly browserengine_onChange: (a: number, b: any) => any;
    readonly browserengine_spaces: (a: number) => any;
    readonly browserengine_sync: (a: number, b: any) => any;
    readonly browserengine_tickets: (a: number, b: number, c: number) => any;
    readonly openInMemory: () => any;
    readonly openPersistent: (a: number, b: number) => any;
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
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true__11: (a: number, b: number, c: any) => void;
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

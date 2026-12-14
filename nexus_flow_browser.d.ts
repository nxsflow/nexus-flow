/* tslint:disable */
/* eslint-disable */

/**
 * A member database in memory, open in this worker.
 */
export class BrowserEngine {
    private constructor();
    free(): void;
    [Symbol.dispose](): void;
    /**
     * Closes the database: its keys and data go with it.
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
     * One sync of the space `spaceId` through the relay `relayUrl`, with a token from
     * `relayToken()` per connection: resolves once the membership arrived and the space is
     * caught up.
     */
    sync(options: any): Promise<any>;
    /**
     * The tickets of the space `spaceId`: `{ projects: [{ id, key, title, tickets }],
     * unassigned }`; empty before a sync caught up with it.
     */
    tickets(space: string): Promise<any>;
}

/**
 * Opens a member database in memory with a fresh identity, whose keys stay in memory only.
 */
export function openInMemory(): Promise<BrowserEngine>;

export type InitInput = RequestInfo | URL | Response | BufferSource | WebAssembly.Module;

export interface InitOutput {
    readonly memory: WebAssembly.Memory;
    readonly __wbg_browserengine_free: (a: number, b: number) => void;
    readonly browserengine_close: (a: number) => any;
    readonly browserengine_invitation: (a: number) => any;
    readonly browserengine_onChange: (a: number, b: any) => any;
    readonly browserengine_sync: (a: number, b: any) => any;
    readonly browserengine_tickets: (a: number, b: number, c: number) => any;
    readonly openInMemory: () => any;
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
    readonly wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true__9: (a: number, b: number, c: any) => void;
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

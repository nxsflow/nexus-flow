/* @ts-self-types="./nexus_flow_browser.d.ts" */

/**
 * A member database, in memory or on OPFS, open in this worker.
 */
export class BrowserEngine {
    static __wrap(ptr) {
        const obj = Object.create(BrowserEngine.prototype);
        obj.__wbg_ptr = ptr;
        BrowserEngineFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        BrowserEngineFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_browserengine_free(ptr, 0);
    }
    /**
     * Closes the database. One in memory takes its keys and data with it; a persistent one keeps
     * them, and its storage is free for the next open.
     * @returns {Promise<any>}
     */
    close() {
        const ret = wasm.browserengine_close(this.__wbg_ptr);
        return ret;
    }
    /**
     * Whether every word is this database's account fingerprint word at its position, counted
     * from 1, ignoring case and the spaces around it: the check on the device the person already
     * uses, after another device paired into the account (NXS-540). The positions come from the
     * other device, drawn at random for this check. Resolves with `false` while the database
     * holds no account. Fewer than three words, a position given twice, one outside 1 to 32, or
     * anything but a list of `{ position, word }` rejects with `invalid`; the answer never says
     * which word did not match.
     * @param {FingerprintWord[]} words
     * @returns {Promise<boolean>}
     */
    fingerprintWordsMatch(words) {
        const ret = wasm.browserengine_fingerprintWordsMatch(this.__wbg_ptr, words);
        return ret;
    }
    /**
     * The fingerprint of this database's account as its 32 words, in order (NXS-540); `null`
     * while a database opened for pairing waits to be paired.
     * @returns {Promise<string[] | null>}
     */
    fingerprintWords() {
        const ret = wasm.browserengine_fingerprintWords(this.__wbg_ptr);
        return ret;
    }
    /**
     * Hands this database's invitation to `nxs` on the loopback, signed under the run's `mac`,
     * and resolves with the loopback's answer once the pairing ended. Rejects with
     * `loopback-blocked` when the browser blocked the request or the person denied the
     * permission, and with `invalid` for a `mac` that is no key.
     * @param {HandOverOptions} options
     * @returns {Promise<HandOverAnswer>}
     */
    handOver(options) {
        const ret = wasm.browserengine_handOver(this.__wbg_ptr, options);
        return ret;
    }
    /**
     * The identity of the account this database is a device of, 64 lowercase hex digits, the
     * same on every device of the account; `null` while a database opened for pairing waits to
     * be paired.
     * @returns {Promise<string | null>}
     */
    identity() {
        const ret = wasm.browserengine_identity(this.__wbg_ptr);
        return ret;
    }
    /**
     * `{ invitation, fingerprint }`, for `nxs member add <invitation> --role app --fingerprint
     * <fingerprint>` on the person's device.
     * @returns {any}
     */
    invitation() {
        const ret = wasm.browserengine_invitation(this.__wbg_ptr);
        return ret;
    }
    /**
     * Calls `listener(spaceId)` after each sync, once per space whose board it changed; returns
     * the function that unsubscribes it.
     * @param {Function} listener
     * @returns {Function}
     */
    onChange(listener) {
        const ret = wasm.browserengine_onChange(this.__wbg_ptr, listener);
        return ret;
    }
    /**
     * Pairs the device whose invitation is `invitation`, which waits for an answer from this
     * database's account, and sends it the answer through the relay; resolves with its member
     * id, 64 hex digits. It works on the account's own database, the one `openPersistent` opens. NoCentralDB adds it as admin wherever this device is admin. A device
     * that no longer waits rejects with `pairing-expired`, a text that is no invitation with
     * `invalid`, and a database that holds no account key with `not-allowed`.
     * @param {PairThroughRelayOptions} options
     * @returns {Promise<string>}
     */
    pairThroughRelay(options) {
        const ret = wasm.browserengine_pairThroughRelay(this.__wbg_ptr, options);
        return ret;
    }
    /**
     * Follows this database's account's pairing mailbox until `close()`: resolves with the
     * handle whose `open()` lists the requests that arrived. A database that holds no account
     * key, such as one waiting to be paired, rejects with `not-allowed`.
     * @param {PairingRelay} options
     * @returns {Promise<PairingRequests>}
     */
    pairingRequests(options) {
        const ret = wasm.browserengine_pairingRequests(this.__wbg_ptr, options);
        return ret;
    }
    /**
     * The recovery code of the account this database created, while the person has not
     * confirmed they stored it; `null` after, and for a database opened for pairing.
     * @returns {Promise<RecoveryCode | null>}
     */
    recoveryCode() {
        const ret = wasm.browserengine_recoveryCode(this.__wbg_ptr);
        return ret;
    }
    /**
     * Asks the account `identity` to pair this database, opened for pairing, by two typed
     * words: resolves with the request, whose 32 `words` the page shows. It rejects as
     * `waitForPairing` does.
     * @param {PairingOptions} options
     * @returns {Promise<PairingRequest>}
     */
    requestPairing(options) {
        const ret = wasm.browserengine_requestPairing(this.__wbg_ptr, options);
        return ret;
    }
    /**
     * The spaces the database holds that a page reads: `[{ spaceId, relayUrl, kind, name }]`, in
     * the order of their ids, without the member's own account space. `relayUrl` is the relay
     * URL the page last gave `sync`, without the token, `null` before a sync; `kind` the space's
     * kind and `name` a repository space's name, each `null` when not known.
     * @returns {Promise<HeldSpace[]>}
     */
    spaces() {
        const ret = wasm.browserengine_spaces(this.__wbg_ptr);
        return ret;
    }
    /**
     * One sync through the relay `relayUrl`, with a token from `relayToken()` per connection:
     * of the space `spaceId`, resolved once its membership arrived and it is caught up, or,
     * without `spaceId`, of every space the database holds, resolved once each is caught up.
     * `onStatus(status)`, when given, is called after each turn a space is not caught up yet,
     * with what the sync waits on.
     * @param {SyncOptions} options
     * @returns {Promise<any>}
     */
    sync(options) {
        const ret = wasm.browserengine_sync(this.__wbg_ptr, options);
        return ret;
    }
    /**
     * The tickets of the space `spaceId`, any space the database holds: `{ projects: [{ id,
     * key, title, tickets }], unassigned }`, each ticket a `TicketItem` with the fields
     * manufakt.io's board shows; empty while the database holds none of the space. The projects, each project's tickets and the
     * unassigned ones are in the `next` order, as `nxs ticket list --sort rank` gives it (status,
     * claimed work first; the goal in focus; priority, an unset one after P4; type; due date;
     * key), and each ticket's `rank` is its position in that order across the space, 0 first.
     * @param {string} space
     * @returns {Promise<Board>}
     */
    tickets(space) {
        const ptr0 = passStringToWasm0(space, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
        const len0 = WASM_VECTOR_LEN;
        const ret = wasm.browserengine_tickets(this.__wbg_ptr, ptr0, len0);
        return ret;
    }
    /**
     * Tells the relay that this database, opened for pairing, waits for an answer from the
     * account `identity`; resolves with the wait. A second wait or request while one is open
     * rejects with `not-allowed`, an identity that is not 64 hex digits with `invalid`, and a
     * relay that holds no mailbox for the account with `no-mailbox`.
     * @param {PairingOptions} options
     * @returns {Promise<PairingWait>}
     */
    waitForPairing(options) {
        const ret = wasm.browserengine_waitForPairing(this.__wbg_ptr, options);
        return ret;
    }
}
if (Symbol.dispose) BrowserEngine.prototype[Symbol.dispose] = BrowserEngine.prototype.free;

/**
 * One open pairing request, as a device of the account shows it.
 */
export class IncomingPairingRequest {
    static __wrap(ptr) {
        const obj = Object.create(IncomingPairingRequest.prototype);
        obj.__wbg_ptr = ptr;
        IncomingPairingRequestFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        IncomingPairingRequestFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_incomingpairingrequest_free(ptr, 0);
    }
    /**
     * Accepts the request with the two words the person typed, in the order of `challenge`, and
     * pairs the requesting member into the account. A word that does not match rejects with
     * `invalid` and leaves the request open; a request no longer open with `pairing-expired`.
     * @param {[string, string]} words
     * @returns {Promise<void>}
     */
    accept(words) {
        const ret = wasm.incomingpairingrequest_accept(this.__wbg_ptr, words);
        return ret;
    }
    /**
     * The two positions, counted from 1 and in order, whose words the person types.
     * @returns {[number, number]}
     */
    get challenge() {
        const ret = wasm.incomingpairingrequest_challenge(this.__wbg_ptr);
        return ret;
    }
    /**
     * Declines the request, which tells the requesting side.
     * @returns {Promise<void>}
     */
    decline() {
        const ret = wasm.incomingpairingrequest_decline(this.__wbg_ptr);
        return ret;
    }
    /**
     * The requesting member's fingerprint as 60 digits, for the person to compare; never its
     * words, which the person types from the requesting side's screen.
     * @returns {string}
     */
    get fingerprint() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.incomingpairingrequest_fingerprint(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * `device` for a new device of the person, `agent` for a pm session.
     * @returns {string}
     */
    get kind() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.incomingpairingrequest_kind(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * The requesting member's id, 64 hex digits.
     * @returns {string}
     */
    get memberId() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.incomingpairingrequest_memberId(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * When the relay took the request.
     * @returns {string}
     */
    get postedAt() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.incomingpairingrequest_postedAt(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * When the request lapses.
     * @returns {string}
     */
    get until() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.incomingpairingrequest_until(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
}
if (Symbol.dispose) IncomingPairingRequest.prototype[Symbol.dispose] = IncomingPairingRequest.prototype.free;

/**
 * A database's open request to an account, by two typed words, from `requestPairing`.
 */
export class PairingRequest {
    static __wrap(ptr) {
        const obj = Object.create(PairingRequest.prototype);
        obj.__wbg_ptr = ptr;
        PairingRequestFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairingRequestFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairingrequest_free(ptr, 0);
    }
    /**
     * Resolves once a device of the account accepted, and the database is a device of that
     * account; rejects with `pairing-declined` when it declined, `pairing-expired` when the
     * request lapsed or was withdrawn.
     * @returns {Promise<void>}
     */
    completed() {
        const ret = wasm.pairingrequest_completed(this.__wbg_ptr);
        return ret;
    }
    /**
     * The request's fingerprint as 60 digits in twelve blocks of five, as the accepting device
     * shows it.
     * @returns {string}
     */
    get fingerprint() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.pairingrequest_fingerprint(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * When the relay lets the request lapse: 10 minutes after it took it.
     * @returns {string}
     */
    get until() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.pairingrequest_until(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Deletes the request at the relay: the account's devices stop showing it, and
     * `completed()` rejects with `pairing-expired`.
     * @returns {Promise<void>}
     */
    withdraw() {
        const ret = wasm.pairingrequest_withdraw(this.__wbg_ptr);
        return ret;
    }
    /**
     * The request's 32 words, in order: the page shows them in eight blocks of four, and the
     * person types the two a device of the account asks for.
     * @returns {string[]}
     */
    get words() {
        const ret = wasm.pairingrequest_words(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) PairingRequest.prototype[Symbol.dispose] = PairingRequest.prototype.free;

/**
 * The account's pairing mailbox, followed until `close()`, from `pairingRequests`.
 */
export class PairingRequests {
    static __wrap(ptr) {
        const obj = Object.create(PairingRequests.prototype);
        obj.__wbg_ptr = ptr;
        PairingRequestsFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairingRequestsFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairingrequests_free(ptr, 0);
    }
    /**
     * Stops following the mailbox.
     */
    close() {
        wasm.pairingrequests_close(this.__wbg_ptr);
    }
    /**
     * The open requests that arrived, oldest first, each with two positions picked anew; a
     * request is accepted through the object of the list that asked for its words.
     * @returns {Promise<IncomingPairingRequest[]>}
     */
    open() {
        const ret = wasm.pairingrequests_open(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) PairingRequests.prototype[Symbol.dispose] = PairingRequests.prototype.free;

/**
 * A database's open wait for an answer from an account, from `waitForPairing`.
 */
export class PairingWait {
    static __wrap(ptr) {
        const obj = Object.create(PairingWait.prototype);
        obj.__wbg_ptr = ptr;
        PairingWaitFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        PairingWaitFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_pairingwait_free(ptr, 0);
    }
    /**
     * Resolves once a device of the account paired the database, which is then a device of that
     * account; rejects with `pairing-expired` once the wait lapsed or was withdrawn.
     * @returns {Promise<void>}
     */
    completed() {
        const ret = wasm.pairingwait_completed(this.__wbg_ptr);
        return ret;
    }
    /**
     * The invitation of the waiting database, to hand to the device of the account that pairs
     * it: the same as `engine.invitation().invitation`.
     * @returns {string}
     */
    get invitation() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.pairingwait_invitation(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * When the relay lets the wait lapse: 10 minutes after it took it.
     * @returns {string}
     */
    get until() {
        let deferred1_0;
        let deferred1_1;
        try {
            const ret = wasm.pairingwait_until(this.__wbg_ptr);
            deferred1_0 = ret[0];
            deferred1_1 = ret[1];
            return getStringFromWasm0(ret[0], ret[1]);
        } finally {
            wasm.__wbindgen_free(deferred1_0, deferred1_1, 1);
        }
    }
    /**
     * Deletes the wait at the relay at once: `completed()` rejects with `pairing-expired`, and a
     * new `waitForPairing` on the database works right away. A wait no longer open rejects with
     * `pairing-expired`.
     * @returns {Promise<void>}
     */
    withdraw() {
        const ret = wasm.pairingwait_withdraw(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) PairingWait.prototype[Symbol.dispose] = PairingWait.prototype.free;

/**
 * The account's recovery code, from `recoveryCode`, which the engine holds until `close()`.
 */
export class RecoveryCode {
    static __wrap(ptr) {
        const obj = Object.create(RecoveryCode.prototype);
        obj.__wbg_ptr = ptr;
        RecoveryCodeFinalization.register(obj, obj.__wbg_ptr, obj);
        return obj;
    }
    __destroy_into_raw() {
        const ptr = this.__wbg_ptr;
        this.__wbg_ptr = 0;
        RecoveryCodeFinalization.unregister(this);
        return ptr;
    }
    free() {
        const ptr = this.__destroy_into_raw();
        wasm.__wbg_recoverycode_free(ptr, 0);
    }
    /**
     * The two positions, counted from 1 and in order, whose words the person types back to
     * `confirm`. They stay the same for this code; the next `recoveryCode()` picks new ones. None
     * after `close()`.
     * @returns {[number, number]}
     */
    get challenge() {
        const ret = wasm.recoverycode_challenge(this.__wbg_ptr);
        return ret;
    }
    /**
     * Confirms that the person stored the code, with the two words typed back in the order of
     * `challenge`; letter case and spacing do not matter. When both match, the database forgets
     * the code, and `recoveryCode()` resolves with `null` from then on. A word that does not
     * match rejects with `invalid`, and the database keeps the code.
     * @param {[string, string]} words
     * @returns {Promise<void>}
     */
    confirm(words) {
        const ret = wasm.recoverycode_confirm(this.__wbg_ptr, words);
        return ret;
    }
    /**
     * The twelve words, in order, for the person to write down or keep in a password manager;
     * none after `close()`.
     * @returns {string[]}
     */
    get words() {
        const ret = wasm.recoverycode_words(this.__wbg_ptr);
        return ret;
    }
}
if (Symbol.dispose) RecoveryCode.prototype[Symbol.dispose] = RecoveryCode.prototype.free;

/**
 * What this browser holds under the name `name` (NXS-586), so that a page chooses its opener
 * before it opens: `null` where no database was opened under it, `"account"` for one that
 * created or recovered its account, `"paired"` or `"waiting"` for one opened for pairing, also
 * while an engine of this worker holds it open. It creates nothing and changes nothing. Rejects with `storage-unavailable` or `storage-failed` as
 * an open would.
 * @param {string} name
 * @returns {Promise<DatabaseKind | null>}
 */
export function exists(name) {
    const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.exists(ptr0, len0);
    return ret;
}

/**
 * Opens the database `name` in this browser for pairing (NXS-535): on OPFS, with its keys in
 * IndexedDB, as `openPersistent` does. Under a name not opened before it makes a new database,
 * which draws a member key and holds no account until a device of the person's account paired
 * it. A pairing database opened before is reopened as it is (NXS-586): the same member, still
 * waiting or with the account it was paired into; `openPersistent(name)` reopens it the same way
 * (NXS-579). A database that created or recovered its account rejects with `not-for-pairing`,
 * and nothing in it changes. One tab of the origin at a time.
 * @param {string} name
 * @returns {Promise<BrowserEngine>}
 */
export function openForPairing(name) {
    const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.openForPairing(ptr0, len0);
    return ret;
}

/**
 * Opens a member database in memory with a fresh identity, whose keys stay in memory only.
 * @returns {Promise<BrowserEngine>}
 */
export function openInMemory() {
    const ret = wasm.openInMemory();
    return ret;
}

/**
 * Opens the member database `name` in this browser (NXS-522): on OPFS, with its keys in
 * IndexedDB, so a reload opens the same member with the spaces and tickets it holds, and needs
 * no new pairing; a name not opened before is a new database that creates an account, whose
 * first device the browser is. It reopens a database of either kind (NXS-579): one it made, and
 * one `openForPairing` made, paired or still waiting, which creates no account space of its
 * own. One tab of the origin at a time. Rejects with `storage-unavailable`, `storage-failed` or
 * `storage-lost`, and never falls back to memory.
 * @param {string} name
 * @returns {Promise<BrowserEngine>}
 */
export function openPersistent(name) {
    const ptr0 = passStringToWasm0(name, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
    const len0 = WASM_VECTOR_LEN;
    const ret = wasm.openPersistent(ptr0, len0);
    return ret;
}
function __wbg_get_imports() {
    const import0 = {
        __proto__: null,
        __wbg_Error_208446807d0d1e30: function(arg0, arg1) {
            const ret = Error(getStringFromWasm0(arg0, arg1));
            return ret;
        },
        __wbg___wbindgen_boolean_get_4f1baf9a00be3c74: function(arg0) {
            const v = arg0;
            const ret = typeof(v) === 'boolean' ? v : undefined;
            return isLikeNone(ret) ? 0xFFFFFF : ret ? 1 : 0;
        },
        __wbg___wbindgen_debug_string_f249a2a76caa9a55: function(arg0, arg1) {
            const ret = debugString(arg1);
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_is_function_741ff2bb612836f5: function(arg0) {
            const ret = typeof(arg0) === 'function';
            return ret;
        },
        __wbg___wbindgen_is_null_c22311b1cc228e3a: function(arg0) {
            const ret = arg0 === null;
            return ret;
        },
        __wbg___wbindgen_is_object_8b968c3ab8e96595: function(arg0) {
            const val = arg0;
            const ret = typeof(val) === 'object' && val !== null;
            return ret;
        },
        __wbg___wbindgen_is_undefined_be5b34249ff1fc15: function(arg0) {
            const ret = arg0 === undefined;
            return ret;
        },
        __wbg___wbindgen_memory_17a1178bc3328ea3: function() {
            const ret = wasm.memory;
            return ret;
        },
        __wbg___wbindgen_number_get_934b640d0889af78: function(arg0, arg1) {
            const obj = arg1;
            const ret = typeof(obj) === 'number' ? obj : undefined;
            getDataViewMemory0().setFloat64((arg0 >>> 0) + 8 * 1, isLikeNone(ret) ? 0 : ret, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, !isLikeNone(ret), true);
        },
        __wbg___wbindgen_string_get_7ce8eee7fd327545: function(arg0, arg1) {
            const obj = arg1;
            const ret = typeof(obj) === 'string' ? obj : undefined;
            var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            var len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg___wbindgen_throw_4c88d8bf264fd984: function(arg0, arg1) {
            throw new Error(getStringFromWasm0(arg0, arg1));
        },
        __wbg__wbg_cb_unref_09736879a3f67559: function(arg0) {
            arg0._wbg_cb_unref();
        },
        __wbg_add_c133d31369f0ece2: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.add(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_body_0da01a9a056907d8: function(arg0) {
            const ret = arg0.body;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_browserengine_new: function(arg0) {
            const ret = BrowserEngine.__wrap(arg0);
            return ret;
        },
        __wbg_buffer_0eaa216bac6b8749: function(arg0) {
            const ret = arg0.buffer;
            return ret;
        },
        __wbg_buffer_aca05a93c046db1a: function(arg0) {
            const ret = arg0.buffer;
            return ret;
        },
        __wbg_byteLength_fa48f24814f5ef46: function(arg0) {
            const ret = arg0.byteLength;
            return ret;
        },
        __wbg_call_40b008ba32f73991: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.call(arg1);
            return ret;
        }, arguments); },
        __wbg_call_a410eb4b59ed5965: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.call(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_call_fc92fee6137d452d: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.call(arg1, arg2, arg3);
            return ret;
        }, arguments); },
        __wbg_cancel_b195250778e9d8e7: function(arg0) {
            const ret = arg0.cancel();
            return ret;
        },
        __wbg_close_264222edec0e3164: function(arg0) {
            arg0.close();
        },
        __wbg_close_5ee9c5fe4e8754a4: function() { return handleError(function (arg0) {
            arg0.close();
        }, arguments); },
        __wbg_close_70d38255291ae4c8: function(arg0) {
            arg0.close();
        },
        __wbg_construct_8670bb4c2b062969: function() { return handleError(function (arg0, arg1) {
            const ret = Reflect.construct(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_createObjectStore_f7cf854ebb8a2b7f: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.createObjectStore(getStringFromWasm0(arg1, arg2));
            return ret;
        }, arguments); },
        __wbg_createSyncAccessHandle_9fc3d780677bd197: function(arg0) {
            const ret = arg0.createSyncAccessHandle();
            return ret;
        },
        __wbg_data_c7e5e8500f1bca2f: function(arg0) {
            const ret = arg0.data;
            return ret;
        },
        __wbg_decrypt_0292ba3613732636: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            const ret = arg0.decrypt(arg1, arg2, getArrayU8FromWasm0(arg3, arg4));
            return ret;
        }, arguments); },
        __wbg_done_57e08d0be6e30c02: function(arg0) {
            const ret = arg0.done;
            return ret;
        },
        __wbg_encrypt_a958ea2fb42e62f3: function() { return handleError(function (arg0, arg1, arg2, arg3, arg4) {
            const ret = arg0.encrypt(arg1, arg2, getArrayU8FromWasm0(arg3, arg4));
            return ret;
        }, arguments); },
        __wbg_entries_643fb9ebab2c33a3: function(arg0) {
            const ret = arg0.entries();
            return ret;
        },
        __wbg_error_029b9735617abe23: function() { return handleError(function (arg0) {
            const ret = arg0.error;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        }, arguments); },
        __wbg_error_37b241daaafbc352: function(arg0) {
            const ret = arg0.error;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_fill_6ab2ffab47cad7ab: function(arg0, arg1, arg2, arg3) {
            const ret = arg0.fill(arg1, arg2 >>> 0, arg3 >>> 0);
            return ret;
        },
        __wbg_flush_34f73503687e5840: function() { return handleError(function (arg0) {
            arg0.flush();
        }, arguments); },
        __wbg_generateKey_57dd0e4027c20a79: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.generateKey(arg1, arg2 !== 0, arg3);
            return ret;
        }, arguments); },
        __wbg_getDate_a44b5f4a8c42a3c3: function(arg0) {
            const ret = arg0.getDate();
            return ret;
        },
        __wbg_getDay_0ea3aef4bf721d1c: function(arg0) {
            const ret = arg0.getDay();
            return ret;
        },
        __wbg_getDirectoryHandle_7250477470a7f35b: function(arg0, arg1, arg2, arg3) {
            const ret = arg0.getDirectoryHandle(getStringFromWasm0(arg1, arg2), arg3);
            return ret;
        },
        __wbg_getDirectory_50787a69f3a13110: function(arg0) {
            const ret = arg0.getDirectory();
            return ret;
        },
        __wbg_getFileHandle_1cb5562219601c4f: function(arg0, arg1, arg2, arg3) {
            const ret = arg0.getFileHandle(getStringFromWasm0(arg1, arg2), arg3);
            return ret;
        },
        __wbg_getFullYear_94114da14f235fca: function(arg0) {
            const ret = arg0.getFullYear();
            return ret;
        },
        __wbg_getHours_d55d13f9f95415bb: function(arg0) {
            const ret = arg0.getHours();
            return ret;
        },
        __wbg_getMinutes_d0d71c490ef83b47: function(arg0) {
            const ret = arg0.getMinutes();
            return ret;
        },
        __wbg_getMonth_a4698d688e95d9bd: function(arg0) {
            const ret = arg0.getMonth();
            return ret;
        },
        __wbg_getRandomValues_15fa0548da91ea1c: function() { return handleError(function (arg0) {
            globalThis.crypto.getRandomValues(arg0);
        }, arguments); },
        __wbg_getRandomValues_5d8c030b527203a6: function() { return handleError(function (arg0, arg1) {
            globalThis.crypto.getRandomValues(getArrayU8FromWasm0(arg0, arg1));
        }, arguments); },
        __wbg_getRandomValues_8b6f1f663e6f188d: function() { return handleError(function (arg0, arg1) {
            globalThis.crypto.getRandomValues(getArrayU8FromWasm0(arg0, arg1));
        }, arguments); },
        __wbg_getReader_fadcafe607253a67: function(arg0) {
            const ret = arg0.getReader();
            return ret;
        },
        __wbg_getSeconds_7143dabeecfaf7d1: function(arg0) {
            const ret = arg0.getSeconds();
            return ret;
        },
        __wbg_getSize_c72004a2a12e972a: function() { return handleError(function (arg0) {
            const ret = arg0.getSize();
            return ret;
        }, arguments); },
        __wbg_getTime_edc91481cbc4cd78: function(arg0) {
            const ret = arg0.getTime();
            return ret;
        },
        __wbg_getTimezoneOffset_87127d92c2c117e9: function(arg0) {
            const ret = arg0.getTimezoneOffset();
            return ret;
        },
        __wbg_get_2080c49015e35254: function() { return handleError(function (arg0, arg1) {
            const ret = Reflect.get(arg0, arg1);
            return ret;
        }, arguments); },
        __wbg_get_3e7d0feae205d645: function() { return handleError(function (arg0, arg1) {
            const ret = arg0.get(arg1);
            return ret;
        }, arguments); },
        __wbg_get_556f1c9a5c587e8c: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg1.get(getStringFromWasm0(arg2, arg3));
            var ptr1 = isLikeNone(ret) ? 0 : passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            var len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        }, arguments); },
        __wbg_get_d7176cfb76d71114: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return ret;
        },
        __wbg_get_unchecked_e6325ad374eff861: function(arg0, arg1) {
            const ret = arg0[arg1 >>> 0];
            return ret;
        },
        __wbg_headers_5fc0106c076eb731: function(arg0) {
            const ret = arg0.headers;
            return ret;
        },
        __wbg_incomingpairingrequest_new: function(arg0) {
            const ret = IncomingPairingRequest.__wrap(arg0);
            return ret;
        },
        __wbg_instanceof_ArrayBuffer_12cdaa4161423e6b: function(arg0) {
            let result;
            try {
                result = arg0 instanceof ArrayBuffer;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_DedicatedWorkerGlobalScope_3f1bee35601e7e7b: function(arg0) {
            let result;
            try {
                result = arg0 instanceof DedicatedWorkerGlobalScope;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_DomException_b0152473e22fa2bf: function(arg0) {
            let result;
            try {
                result = arg0 instanceof DOMException;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_IdbOpenDbRequest_302eb3a40ed4cc32: function(arg0) {
            let result;
            try {
                result = arg0 instanceof IDBOpenDBRequest;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_MessageEvent_7f71d71db210f737: function(arg0) {
            let result;
            try {
                result = arg0 instanceof MessageEvent;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_Promise_59148c6049d0e3a0: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Promise;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_ReadableStreamDefaultReader_2fe8bbe95ede87e3: function(arg0) {
            let result;
            try {
                result = arg0 instanceof ReadableStreamDefaultReader;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_Response_5b0b4f7f1daeae51: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Response;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_instanceof_Uint8Array_d7aeb0dcb3108fea: function(arg0) {
            let result;
            try {
                result = arg0 instanceof Uint8Array;
            } catch (_) {
                result = false;
            }
            const ret = result;
            return ret;
        },
        __wbg_isArray_bcf1376d0d732d08: function(arg0) {
            const ret = Array.isArray(arg0);
            return ret;
        },
        __wbg_length_186163212ffe79c3: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_length_b03a0fabb109b1e9: function(arg0) {
            const ret = arg0.length;
            return ret;
        },
        __wbg_name_7d5a865f2ff82e44: function(arg0, arg1) {
            const ret = arg1.name;
            const ptr1 = passStringToWasm0(ret, wasm.__wbindgen_malloc, wasm.__wbindgen_realloc);
            const len1 = WASM_VECTOR_LEN;
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 1, len1, true);
            getDataViewMemory0().setInt32((arg0 >>> 0) + 4 * 0, ptr1, true);
        },
        __wbg_navigator_9641ab32fa612dd1: function(arg0) {
            const ret = arg0.navigator;
            return ret;
        },
        __wbg_new_0_36d738a0c8cfac43: function() {
            const ret = new Date();
            return ret;
        },
        __wbg_new_13de428334042d26: function(arg0) {
            const ret = new Uint8Array(arg0);
            return ret;
        },
        __wbg_new_37eb45aaf5eeb820: function() {
            const ret = new Array();
            return ret;
        },
        __wbg_new_3e95cd7386bb9a6c: function(arg0) {
            const ret = new Date(arg0);
            return ret;
        },
        __wbg_new_68957d2a912dfa0a: function(arg0) {
            const ret = new Int32Array(arg0);
            return ret;
        },
        __wbg_new_ba40181b3f24ac80: function(arg0, arg1) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = (arg0, arg1) => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined_______true_(a, state0.b, arg0, arg1);
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = new Promise(cb0);
                return ret;
            } finally {
                state0.a = 0;
            }
        },
        __wbg_new_cd4348290afae586: function() {
            const ret = new Object();
            return ret;
        },
        __wbg_new_d72daa1c90ded389: function() { return handleError(function (arg0, arg1) {
            const ret = new WebSocket(getStringFromWasm0(arg0, arg1));
            return ret;
        }, arguments); },
        __wbg_new_from_slice_b8daf545a41c6aa0: function(arg0, arg1) {
            const ret = new Uint8Array(getArrayU8FromWasm0(arg0, arg1));
            return ret;
        },
        __wbg_new_typed_e09da9dae6ee5935: function(arg0, arg1) {
            try {
                var state0 = {a: arg0, b: arg1};
                var cb0 = (arg0, arg1) => {
                    const a = state0.a;
                    state0.a = 0;
                    try {
                        return wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined_______true_(a, state0.b, arg0, arg1);
                    } finally {
                        state0.a = a;
                    }
                };
                const ret = new Promise(cb0);
                return ret;
            } finally {
                state0.a = 0;
            }
        },
        __wbg_new_with_length_01b143a7e5dd5a3e: function(arg0) {
            const ret = new Uint8Array(arg0 >>> 0);
            return ret;
        },
        __wbg_new_with_str_and_init_d9f6b5611184e16b: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = new Request(getStringFromWasm0(arg0, arg1), arg2);
            return ret;
        }, arguments); },
        __wbg_new_with_year_month_day_2b03abbebcc8f077: function(arg0, arg1, arg2) {
            const ret = new Date(arg0 >>> 0, arg1, arg2);
            return ret;
        },
        __wbg_next_040cd66fe7246513: function() { return handleError(function (arg0) {
            const ret = arg0.next();
            return ret;
        }, arguments); },
        __wbg_now_463ac581d2fc7ea3: function() {
            const ret = Date.now();
            return ret;
        },
        __wbg_objectStore_a2b5ae038954c7ba: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.objectStore(getStringFromWasm0(arg1, arg2));
            return ret;
        }, arguments); },
        __wbg_of_027eb15371aac932: function(arg0) {
            const ret = Array.of(arg0);
            return ret;
        },
        __wbg_of_e7ea0fcd535c1444: function(arg0, arg1) {
            const ret = Array.of(arg0, arg1);
            return ret;
        },
        __wbg_open_0b7832f51fde5a5f: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.open(getStringFromWasm0(arg1, arg2), arg3 >>> 0);
            return ret;
        }, arguments); },
        __wbg_pairingrequest_new: function(arg0) {
            const ret = PairingRequest.__wrap(arg0);
            return ret;
        },
        __wbg_pairingrequests_new: function(arg0) {
            const ret = PairingRequests.__wrap(arg0);
            return ret;
        },
        __wbg_pairingwait_new: function(arg0) {
            const ret = PairingWait.__wrap(arg0);
            return ret;
        },
        __wbg_parse_c3f72b5a24f83c01: function() { return handleError(function (arg0, arg1) {
            const ret = JSON.parse(getStringFromWasm0(arg0, arg1));
            return ret;
        }, arguments); },
        __wbg_prototypesetcall_13162965d1fe7aa3: function(arg0, arg1, arg2) {
            Uint8Array.prototype.set.call(getArrayU8FromWasm0(arg0, arg1), arg2);
        },
        __wbg_push_c9f4893fc209f768: function(arg0, arg1) {
            const ret = arg0.push(arg1);
            return ret;
        },
        __wbg_put_45e63ad2e48de8d7: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = arg0.put(arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_queueMicrotask_1e8503a8a690f0a3: function(arg0) {
            const ret = arg0.queueMicrotask;
            return ret;
        },
        __wbg_queueMicrotask_4a1a4d8dd332373b: function(arg0) {
            queueMicrotask(arg0);
        },
        __wbg_random_df36b90cd78a7d54: function() {
            const ret = Math.random();
            return ret;
        },
        __wbg_read_e3bea75dace70752: function(arg0) {
            const ret = arg0.read();
            return ret;
        },
        __wbg_read_fd16d549b57ad237: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.read(getArrayU8FromWasm0(arg1, arg2), arg3);
            return ret;
        }, arguments); },
        __wbg_readyState_039bc047141a5f6d: function(arg0) {
            const ret = arg0.readyState;
            return ret;
        },
        __wbg_recoverycode_new: function(arg0) {
            const ret = RecoveryCode.__wrap(arg0);
            return ret;
        },
        __wbg_removeEntry_81c62dd6ae8e3673: function(arg0, arg1, arg2) {
            const ret = arg0.removeEntry(getStringFromWasm0(arg1, arg2));
            return ret;
        },
        __wbg_resolve_dbf78ab4942478b0: function(arg0) {
            const ret = Promise.resolve(arg0);
            return ret;
        },
        __wbg_result_11a492b710594c52: function() { return handleError(function (arg0) {
            const ret = arg0.result;
            return ret;
        }, arguments); },
        __wbg_send_cd51063ca1be4d0f: function() { return handleError(function (arg0, arg1, arg2) {
            arg0.send(getStringFromWasm0(arg1, arg2));
        }, arguments); },
        __wbg_set_2793479888329cb6: function() { return handleError(function (arg0, arg1, arg2) {
            const ret = Reflect.set(arg0, arg1, arg2);
            return ret;
        }, arguments); },
        __wbg_set_additional_data_u8_array_1a7f495d8c9e3238: function(arg0, arg1) {
            arg0.additionalData = arg1;
        },
        __wbg_set_at_f569a2586a7350aa: function(arg0, arg1) {
            arg0.at = arg1;
        },
        __wbg_set_binaryType_d5b4dafd0f127fb2: function(arg0, arg1) {
            arg0.binaryType = __wbindgen_enum_BinaryType[arg1];
        },
        __wbg_set_body_877d5251e78ca815: function(arg0, arg1) {
            arg0.body = arg1;
        },
        __wbg_set_create_29c03b2d68cbe451: function(arg0, arg1) {
            arg0.create = arg1 !== 0;
        },
        __wbg_set_create_8034c70deebee24f: function(arg0, arg1) {
            arg0.create = arg1 !== 0;
        },
        __wbg_set_iv_ed5385052ec4e125: function(arg0, arg1) {
            arg0.iv = arg1;
        },
        __wbg_set_length_c59d0e2a55bffafe: function(arg0, arg1) {
            arg0.length = arg1;
        },
        __wbg_set_method_639e69af35614d36: function(arg0, arg1, arg2) {
            arg0.method = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_name_1901b97d4db16f01: function(arg0, arg1, arg2) {
            arg0.name = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_name_cad61b43483f8727: function(arg0, arg1, arg2) {
            arg0.name = getStringFromWasm0(arg1, arg2);
        },
        __wbg_set_onabort_7ebb01d240653002: function(arg0, arg1) {
            arg0.onabort = arg1;
        },
        __wbg_set_onclose_078935cf8d0fb024: function(arg0, arg1) {
            arg0.onclose = arg1;
        },
        __wbg_set_oncomplete_0d4e18f44844f3be: function(arg0, arg1) {
            arg0.oncomplete = arg1;
        },
        __wbg_set_onerror_01c46f9c43941951: function(arg0, arg1) {
            arg0.onerror = arg1;
        },
        __wbg_set_onerror_d0d22f3fd04b6cdf: function(arg0, arg1) {
            arg0.onerror = arg1;
        },
        __wbg_set_onerror_f7f089f7f059501c: function(arg0, arg1) {
            arg0.onerror = arg1;
        },
        __wbg_set_onmessage_26abc49cfa5f9ffc: function(arg0, arg1) {
            arg0.onmessage = arg1;
        },
        __wbg_set_onopen_757be120cc7b1ea6: function(arg0, arg1) {
            arg0.onopen = arg1;
        },
        __wbg_set_onsuccess_8fa3ed2b93e36cae: function(arg0, arg1) {
            arg0.onsuccess = arg1;
        },
        __wbg_set_onupgradeneeded_e977e06888863122: function(arg0, arg1) {
            arg0.onupgradeneeded = arg1;
        },
        __wbg_set_redirect_a95a432ab7d10765: function(arg0, arg1) {
            arg0.redirect = __wbindgen_enum_RequestRedirect[arg1];
        },
        __wbg_static_accessor_GLOBAL_THIS_003ee833af9699fc: function() {
            const ret = typeof globalThis === 'undefined' ? undefined : globalThis;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_GLOBAL_e4293fb22cbe77da: function() {
            const ret = typeof global === 'undefined' ? undefined : global;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_SELF_53bb20457401453d: function() {
            const ret = typeof self === 'undefined' ? undefined : self;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_static_accessor_WINDOW_b5e0810bfecb7feb: function() {
            const ret = typeof window === 'undefined' ? undefined : window;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_status_cb85b6c8d1769fa1: function(arg0) {
            const ret = arg0.status;
            return ret;
        },
        __wbg_storage_681cb2810b22dae6: function(arg0) {
            const ret = arg0.storage;
            return ret;
        },
        __wbg_stringify_0a0fbf2ef722380a: function() { return handleError(function (arg0) {
            const ret = JSON.stringify(arg0);
            return ret;
        }, arguments); },
        __wbg_subtle_28bc23a1c3440ebf: function(arg0) {
            const ret = arg0.subtle;
            return ret;
        },
        __wbg_target_e5cd9c7aa87dd8df: function(arg0) {
            const ret = arg0.target;
            return isLikeNone(ret) ? 0 : addToExternrefTable0(ret);
        },
        __wbg_then_656f253a5dd7d8ea: function(arg0, arg1, arg2) {
            const ret = arg0.then(arg1, arg2);
            return ret;
        },
        __wbg_then_e3f7f2d365708be8: function(arg0, arg1) {
            const ret = arg0.then(arg1);
            return ret;
        },
        __wbg_transaction_f9e5d72d1bce352d: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.transaction(getStringFromWasm0(arg1, arg2), __wbindgen_enum_IdbTransactionMode[arg3]);
            return ret;
        }, arguments); },
        __wbg_truncate_5f8dea9c665ccb45: function() { return handleError(function (arg0, arg1) {
            arg0.truncate(arg1);
        }, arguments); },
        __wbg_truncate_a0d3eb3d7c2331e0: function() { return handleError(function (arg0, arg1) {
            arg0.truncate(arg1 >>> 0);
        }, arguments); },
        __wbg_value_e0f328965e184931: function(arg0) {
            const ret = arg0.value;
            return ret;
        },
        __wbg_wait_e2865064bee94744: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = Atomics.wait(arg0, arg1 >>> 0, arg2, arg3);
            return ret;
        }, arguments); },
        __wbg_write_d97a1c0a72df2595: function() { return handleError(function (arg0, arg1, arg2, arg3) {
            const ret = arg0.write(getArrayU8FromWasm0(arg1, arg2), arg3);
            return ret;
        }, arguments); },
        __wbindgen_generic_0000000000000001: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref], shim_idx: 1404, ret: Result(Unit), inner_ret: Some(Result(Unit)) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_a92686c0eb73a5bf___JsError___true_);
            return ret;
        },
        __wbindgen_generic_0000000000000002: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [Externref], shim_idx: 449, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true_);
            return ret;
        },
        __wbindgen_generic_0000000000000003: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [NamedExternref("Event")], shim_idx: 449, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true__44);
            return ret;
        },
        __wbindgen_generic_0000000000000004: function(arg0, arg1) {
            // Cast intrinsic for `Closure(Closure { owned: true, function: Function { arguments: [], shim_idx: 309, ret: Unit, inner_ret: Some(Unit) }, mutable: true }) -> Externref`.
            const ret = makeMutClosure(arg0, arg1, wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke_______true_);
            return ret;
        },
        __wbindgen_generic_0000000000000005: function(arg0) {
            // Cast intrinsic for `F64 -> Externref`.
            const ret = arg0;
            return ret;
        },
        __wbindgen_generic_0000000000000006: function(arg0, arg1) {
            // Cast intrinsic for `Ref(String) -> Externref`.
            const ret = getStringFromWasm0(arg0, arg1);
            return ret;
        },
        __wbindgen_init_externref_table: function() {
            const table = wasm.__wbindgen_externrefs;
            table.set(0, undefined);
            table.set(1024, undefined);
            table.set(1025, null);
            table.set(1026, true);
            table.set(1027, false);
        },
    };
    return {
        __proto__: null,
        "./nexus_flow_browser_bg.js": import0,
    };
}

function wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke_______true_(arg0, arg1) {
    wasm.wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke_______true_(arg0, arg1);
}

function wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true_(arg0, arg1, arg2) {
    wasm.wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true_(arg0, arg1, arg2);
}

function wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true__44(arg0, arg1, arg2) {
    wasm.wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue______true__44(arg0, arg1, arg2);
}

function wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_a92686c0eb73a5bf___JsError___true_(arg0, arg1, arg2) {
    const ret = wasm.wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___wasm_bindgen_a92686c0eb73a5bf___JsValue__core_37ee0ce0c4cd57d5___result__Result_____wasm_bindgen_a92686c0eb73a5bf___JsError___true_(arg0, arg1, arg2);
    if (ret[1]) {
        throw takeFromExternrefTable0(ret[0]);
    }
}

function wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined_______true_(arg0, arg1, arg2, arg3) {
    wasm.wasm_bindgen_a92686c0eb73a5bf___convert__closures_____invoke___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined___js_sys_dda1d361d3521da7___Function_fn_wasm_bindgen_a92686c0eb73a5bf___JsValue_____wasm_bindgen_a92686c0eb73a5bf___sys__Undefined_______true_(arg0, arg1, arg2, arg3);
}


const __wbindgen_enum_BinaryType = ["blob", "arraybuffer"];


const __wbindgen_enum_IdbTransactionMode = ["readonly", "readwrite", "versionchange", "readwriteflush", "cleanup"];


const __wbindgen_enum_RequestRedirect = ["follow", "error", "manual"];
const BrowserEngineFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_browserengine_free(ptr, 1));
const IncomingPairingRequestFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_incomingpairingrequest_free(ptr, 1));
const PairingRequestFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairingrequest_free(ptr, 1));
const PairingRequestsFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairingrequests_free(ptr, 1));
const PairingWaitFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_pairingwait_free(ptr, 1));
const RecoveryCodeFinalization = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(ptr => wasm.__wbg_recoverycode_free(ptr, 1));

function addToExternrefTable0(obj) {
    const idx = wasm.__externref_table_alloc();
    wasm.__wbindgen_externrefs.set(idx, obj);
    return idx;
}

const CLOSURE_DTORS = (typeof FinalizationRegistry === 'undefined')
    ? { register: () => {}, unregister: () => {} }
    : new FinalizationRegistry(state => wasm.__wbindgen_destroy_closure(state.a, state.b));

function debugString(val) {
    switch (typeof val) {
        // primitive types
        case 'number':
        case 'boolean':
        case 'undefined':
        return `${val}`;
        case 'string':
        return JSON.stringify(val);
        case 'bigint':
        return `${val}n`;
        case 'symbol':
        return val.description !== undefined
            ? `Symbol(${val.description})`
            : 'Symbol';
        case 'function':
        return typeof val.name === 'string' && val.name !== ''
            ? `Function(${val.name})`
            : 'Function';
        case 'object': {
            if (val === null) {
                return 'null';
            }
            // objects
            if (Array.isArray(val)) {
                return '[' + Array.from(val, debugString).join(', ') + ']';
            }
            // errors
            if (val instanceof Error) {
                return `${val.name}: ${val.message}\n${val.stack}`;
            }

            const toStringOutput = toString.call(val);
            // Test for built-in
            const className = /\[object ([^\]]+)\]/.exec(toStringOutput)?.[1];

            // Failed to match the standard '[object ClassName]'
            if (className === undefined) {
                return toStringOutput;
            }
            if (className === 'Object') {
                // we're a user defined class or Object
                // JSON.stringify avoids problems with cycles, and is generally much
                // easier than looping through ownProperties of `val`.
                try {
                    return 'Object(' + JSON.stringify(val) + ')';
                } catch (_) {
                    return 'Object';
                }
            }
            // TODO we could test for more things here, like `Set`s and `Map`s.
            return className;
        }
        // Per MDN: 'This list of values is exhaustive.'
        // https://developer.mozilla.org/en-US/docs/Web/JavaScript/Reference/Operators/typeof#description
    }
}

function getArrayU8FromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return getUint8ArrayMemory0().subarray(ptr / 1, ptr / 1 + len);
}

let cachedDataViewMemory0 = null;
function getDataViewMemory0() {
    if (cachedDataViewMemory0 === null || cachedDataViewMemory0.buffer.detached === true || (cachedDataViewMemory0.buffer.detached === undefined && cachedDataViewMemory0.buffer !== wasm.memory.buffer)) {
        cachedDataViewMemory0 = new DataView(wasm.memory.buffer);
    }
    return cachedDataViewMemory0;
}

function getStringFromWasm0(ptr, len) {
    ptr = ptr >>> 0;
    return decodeText(getUint8ArrayMemory0().subarray(ptr, ptr + len));
}

let cachedUint8ArrayMemory0 = null;
function getUint8ArrayMemory0() {
    if (cachedUint8ArrayMemory0 === null || cachedUint8ArrayMemory0.byteLength === 0) {
        cachedUint8ArrayMemory0 = new Uint8Array(wasm.memory.buffer);
    }
    return cachedUint8ArrayMemory0;
}

function handleError(f, args) {
    try {
        return f.apply(this, args);
    } catch (e) {
        const idx = addToExternrefTable0(e);
        wasm.__wbindgen_exn_store(idx);
    }
}

function isLikeNone(x) {
    return x === undefined || x === null;
}

function makeMutClosure(arg0, arg1, f) {
    const state = { a: arg0, b: arg1, cnt: 1 };
    const real = (...args) => {

        // First up with a closure we increment the internal reference
        // count. This ensures that the Rust closure environment won't
        // be deallocated while we're invoking it.
        state.cnt++;
        const a = state.a;
        state.a = 0;
        try {
            return f(a, state.b, ...args);
        } finally {
            state.a = a;
            real._wbg_cb_unref();
        }
    };
    real._wbg_cb_unref = () => {
        if (--state.cnt === 0) {
            wasm.__wbindgen_destroy_closure(state.a, state.b);
            state.a = 0;
            CLOSURE_DTORS.unregister(state);
        }
    };
    CLOSURE_DTORS.register(real, state, state);
    return real;
}

function passStringToWasm0(arg, malloc, realloc) {
    if (realloc === undefined) {
        const buf = cachedTextEncoder.encode(arg);
        const ptr = malloc(buf.length, 1) >>> 0;
        getUint8ArrayMemory0().subarray(ptr, ptr + buf.length).set(buf);
        WASM_VECTOR_LEN = buf.length;
        return ptr;
    }

    let len = arg.length;
    let ptr = malloc(len, 1) >>> 0;

    const mem = getUint8ArrayMemory0();

    let offset = 0;

    for (; offset < len; offset++) {
        const code = arg.charCodeAt(offset);
        if (code > 0x7F) break;
        mem[ptr + offset] = code;
    }
    if (offset !== len) {
        if (offset !== 0) {
            arg = arg.slice(offset);
        }
        ptr = realloc(ptr, len, len = offset + arg.length * 3, 1) >>> 0;
        const view = getUint8ArrayMemory0().subarray(ptr + offset, ptr + len);
        const ret = cachedTextEncoder.encodeInto(arg, view);

        offset += ret.written;
        ptr = realloc(ptr, len, offset, 1) >>> 0;
    }

    WASM_VECTOR_LEN = offset;
    return ptr;
}

function takeFromExternrefTable0(idx) {
    const value = wasm.__wbindgen_externrefs.get(idx);
    wasm.__externref_table_dealloc(idx);
    return value;
}

let cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
cachedTextDecoder.decode();
const MAX_SAFARI_DECODE_BYTES = 2146435072;
let numBytesDecoded = 0;
function decodeText(bytes) {
    numBytesDecoded += bytes.length;
    if (numBytesDecoded >= MAX_SAFARI_DECODE_BYTES) {
        cachedTextDecoder = new TextDecoder('utf-8', { ignoreBOM: true });
        cachedTextDecoder.decode();
        numBytesDecoded = bytes.length;
    }
    return cachedTextDecoder.decode(bytes);
}

const cachedTextEncoder = new TextEncoder();

if (!('encodeInto' in cachedTextEncoder)) {
    cachedTextEncoder.encodeInto = function (arg, view) {
        const buf = cachedTextEncoder.encode(arg);
        view.set(buf);
        return {
            read: arg.length,
            written: buf.length
        };
    };
}

let WASM_VECTOR_LEN = 0;

let wasmModule, wasmInstance, wasm;
function __wbg_finalize_init(instance, module) {
    wasmInstance = instance;
    wasm = instance.exports;
    wasmModule = module;
    cachedDataViewMemory0 = null;
    cachedUint8ArrayMemory0 = null;
    wasm.__wbindgen_start();
    return wasm;
}

async function __wbg_load(module, imports) {
    if (typeof Response === 'function' && module instanceof Response) {
        if (!module.ok) {
            throw new Error(`failed to fetch Wasm: ${module.status} ${module.statusText} fetching '${module.url}'`);
        }

        if (typeof WebAssembly.instantiateStreaming === 'function') {
            try {
                return await WebAssembly.instantiateStreaming(module, imports);
            } catch (e) {
                const validResponse = expectedResponseType(module.type);

                if (validResponse && module.headers.get('Content-Type') !== 'application/wasm') {
                    console.warn("`WebAssembly.instantiateStreaming` failed because your server does not serve Wasm with `application/wasm` MIME type. Falling back to `WebAssembly.instantiate` which is slower. Original error:\n", e);

                } else { throw e; }
            }
        }

        const bytes = await module.arrayBuffer();
        return await WebAssembly.instantiate(bytes, imports);
    } else {
        const instance = await WebAssembly.instantiate(module, imports);

        if (instance instanceof WebAssembly.Instance) {
            return { instance, module };
        } else {
            return instance;
        }
    }

    function expectedResponseType(type) {
        switch (type) {
            case 'basic': case 'cors': case 'default': return true;
        }
        return false;
    }
}

function initSync(module) {
    if (wasm !== undefined) return wasm;


    if (module !== undefined) {
        if (Object.getPrototypeOf(module) === Object.prototype) {
            ({module} = module)
        } else {
            console.warn('using deprecated parameters for `initSync()`; pass a single object instead')
        }
    }

    const imports = __wbg_get_imports();
    if (!(module instanceof WebAssembly.Module)) {
        module = new WebAssembly.Module(module);
    }
    const instance = new WebAssembly.Instance(module, imports);
    return __wbg_finalize_init(instance, module);
}

let __wbg_init_promise;
async function __wbg_init(module_or_path) {
    if (wasm !== undefined) return wasm;
    if (__wbg_init_promise === undefined) {
        __wbg_init_promise = __wbg_init_once(module_or_path);
        __wbg_init_promise.catch(() => { __wbg_init_promise = undefined; });
    }
    return __wbg_init_promise;
}

async function __wbg_init_once(module_or_path) {

    if (module_or_path !== undefined) {
        if (Object.getPrototypeOf(module_or_path) === Object.prototype) {
            ({module_or_path} = module_or_path)
        } else {
            console.warn('using deprecated parameters for the initialization function; pass a single object instead')
        }
    }

    if (module_or_path === undefined) {
        module_or_path = new URL('nexus_flow_browser_bg.wasm', import.meta.url);
    }
    const imports = __wbg_get_imports();

    if (typeof module_or_path === 'string' || (typeof Request === 'function' && module_or_path instanceof Request) || (typeof URL === 'function' && module_or_path instanceof URL)) {
        module_or_path = fetch(module_or_path);
    }

    const { instance, module } = await __wbg_load(await module_or_path, imports);

    return __wbg_finalize_init(instance, module);
}

export { initSync, __wbg_init as default };

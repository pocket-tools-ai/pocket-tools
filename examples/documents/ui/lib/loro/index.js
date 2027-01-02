import { LoroDoc, LoroText, EphemeralStoreWasm, UndoManager, isValidContainerId, AwarenessWasm, callPendingEvents } from './loro_wasm.js';
export * from './loro_wasm.js';
export { default } from './loro_wasm.js';

/**
 * @deprecated Please use LoroDoc
 */
class Loro extends LoroDoc {
}
const CONTAINER_TYPES = [
    "Map",
    "Text",
    "List",
    "Tree",
    "MovableList",
    "Counter",
];
function isContainerId(s) {
    return typeof s === "string" && s.startsWith("cid:") && isValidContainerId(s);
}
/**  Whether the value is a container.
 *
 * # Example
 *
 * ```ts
 * const doc = new LoroDoc();
 * const map = doc.getMap("map");
 * const list = doc.getList("list");
 * const text = doc.getText("text");
 * isContainer(map); // true
 * isContainer(list); // true
 * isContainer(text); // true
 * isContainer(123); // false
 * isContainer("123"); // false
 * isContainer({}); // false
 * ```
 */
function isContainer(value) {
    if (typeof value !== "object" || value == null) {
        return false;
    }
    const p = Object.getPrototypeOf(value);
    if (p == null || typeof p !== "object" || typeof p["kind"] !== "function") {
        return false;
    }
    return CONTAINER_TYPES.includes(value.kind());
}
/**  Get the type of a value that may be a container.
 *
 * # Example
 *
 * ```ts
 * const doc = new LoroDoc();
 * const map = doc.getMap("map");
 * const list = doc.getList("list");
 * const text = doc.getText("text");
 * getType(map); // "Map"
 * getType(list); // "List"
 * getType(text); // "Text"
 * getType(123); // "Json"
 * getType("123"); // "Json"
 * getType({}); // "Json"
 * ```
 */
function getType(value) {
    if (isContainer(value)) {
        return value.kind();
    }
    return "Json";
}
function newContainerID(id, type) {
    return `cid:${id.counter}@${id.peer}:${type}`;
}
function newRootContainerID(name, type) {
    return `cid:root-${name}:${type}`;
}
const SYMBOL_DISPOSE = Symbol.dispose ??
    Symbol.for("Symbol.dispose");
class ManagedPeriodicHandle {
    constructor(options) {
        this.name = options.name;
        this.intervalMs = options.intervalMs;
        this.isIdle = options.isIdle;
        this.onTick = options.onTick;
        this.state = { alive: true, inner: options.inner, timer: undefined };
    }
    require() {
        if (!this.state.alive) {
            throw new Error(`${this.name} has been destroyed`);
        }
        return this.state.inner;
    }
    mutate(fn) {
        const inner = this.require();
        try {
            return fn(inner);
        }
        finally {
            this.ensureTimer();
        }
    }
    destroy(onBeforeFree) {
        if (!this.state.alive)
            return;
        const { inner, timer } = this.state;
        // Transition state and clear the timer before callbacks or freeing `inner`
        // so reentrant destroy/mutations from listeners are safe and idempotent.
        this.state = { alive: false };
        if (timer !== undefined)
            clearInterval(timer);
        try {
            onBeforeFree?.();
        }
        finally {
            if (inner.__wbg_ptr !== 0) {
                inner.free();
            }
        }
    }
    ensureTimer() {
        const state = this.state;
        if (!state.alive || state.timer !== undefined || this.isIdle(state.inner)) {
            return;
        }
        const timer = setInterval(() => {
            const current = this.state;
            if (!current.alive) {
                clearInterval(timer);
                return;
            }
            try {
                this.onTick(current.inner);
            }
            finally {
                if (!this.state.alive || this.isIdle(this.state.inner)) {
                    clearInterval(timer);
                    if (this.state.alive && this.state.timer === timer) {
                        this.state.timer = undefined;
                    }
                }
            }
        }, this.intervalMs);
        state.timer = timer;
    }
}
/**
 * @deprecated Please use `EphemeralStore` instead.
 *
 * Awareness is a structure that allows to track the ephemeral state of the peers.
 *
 * If we don't receive a state update from a peer within the timeout, we will remove their state.
 * The timeout is in milliseconds. This can be used to handle the offline state of a peer.
 */
class Awareness {
    constructor(peer, timeout = 30000) {
        this.listeners = new Set();
        this.peer = peer;
        this.handle = new ManagedPeriodicHandle({
            name: "Awareness",
            inner: new AwarenessWasm(peer, timeout),
            intervalMs: timeout / 2,
            isIdle: (inner) => inner.isEmpty(),
            onTick: (inner) => {
                const removed = inner.removeOutdated();
                if (removed.length > 0) {
                    this.listeners.forEach((listener) => {
                        listener({ updated: [], added: [], removed }, "timeout");
                    });
                }
            },
        });
    }
    get inner() {
        return this.handle.require();
    }
    apply(bytes, origin = "remote") {
        this.handle.mutate((inner) => {
            const { updated, added } = inner.apply(bytes);
            this.listeners.forEach((listener) => {
                listener({ updated, added, removed: [] }, origin);
            });
        });
    }
    setLocalState(state) {
        this.handle.mutate((inner) => {
            const wasEmpty = inner.getState(this.peer) == null;
            inner.setLocalState(state);
            const peer = inner.peer();
            this.listeners.forEach((listener) => {
                listener(wasEmpty
                    ? { updated: [], added: [peer], removed: [] }
                    : { updated: [peer], added: [], removed: [] }, "local");
            });
        });
    }
    getLocalState() {
        return this.inner.getState(this.peer);
    }
    getAllStates() {
        return this.inner.getAllStates();
    }
    encode(peers) {
        return this.inner.encode(peers);
    }
    encodeAll() {
        return this.inner.encodeAll();
    }
    addListener(listener) {
        this.handle.require();
        this.listeners.add(listener);
    }
    removeListener(listener) {
        this.listeners.delete(listener);
    }
    peers() {
        return this.inner.peers();
    }
    destroy() {
        this.handle.destroy(() => {
            this.listeners.clear();
        });
    }
    free() {
        this.destroy();
    }
    [SYMBOL_DISPOSE]() {
        this.destroy();
    }
}
/**
 * EphemeralStore tracks ephemeral key-value state across peers.
 *
 * - Use it for lightweight presence/state like cursors, selections, and UI hints.
 * - Conflict resolution is timestamp-based LWW (Last-Write-Wins) per key.
 * - Timeout unit: milliseconds.
 * - After timeout: keys are considered expired. They are omitted from
 *   `encode(key)`, `encodeAll()` and `getAllStates()`. A periodic cleanup runs
 *   while the store is non-empty and removes expired keys; when removals happen
 *   subscribers receive an event with `by: "timeout"` and the `removed` keys.
 *
 * See: https://loro.dev/docs/tutorial/ephemeral
 *
 * @param timeout Inactivity timeout in milliseconds (default: 30000). If a key
 * doesn't receive updates within this duration, it will expire and be removed
 * on the next cleanup tick.
 *
 * @example
 * ```ts
 * const store = new EphemeralStore();
 * const store2 = new EphemeralStore();
 * // Subscribe to local updates and forward over the wire
 * store.subscribeLocalUpdates((data) => {
 *   store2.apply(data);
 * });
 * // Subscribe to all updates (including removals by timeout)
 * store2.subscribe((event) => {
 *   console.log("event:", event);
 * });
 * // Set a value
 * store.set("key", "value");
 * // Encode the value
 * const encoded = store.encode("key");
 * // Apply the encoded value
 * store2.apply(encoded);
 * ```
 */
class EphemeralStore {
    constructor(timeout = 30000) {
        this.handle = new ManagedPeriodicHandle({
            name: "EphemeralStore",
            inner: new EphemeralStoreWasm(timeout),
            intervalMs: timeout / 2,
            isIdle: (inner) => !inner.hasEntries(),
            onTick: (inner) => inner.removeOutdated(),
        });
    }
    get inner() {
        return this.handle.require();
    }
    apply(bytes) {
        this.handle.mutate((inner) => inner.apply(bytes));
    }
    set(key, value) {
        this.handle.mutate((inner) => inner.set(key, value));
    }
    delete(key) {
        this.handle.mutate((inner) => inner.delete(key));
    }
    get(key) {
        return this.inner.get(key);
    }
    getAllStates() {
        return this.inner.getAllStates();
    }
    encode(key) {
        return this.inner.encode(key);
    }
    encodeAll() {
        return this.inner.encodeAll();
    }
    keys() {
        return this.inner.keys();
    }
    destroy() {
        this.handle.destroy();
    }
    free() {
        this.destroy();
    }
    [SYMBOL_DISPOSE]() {
        this.destroy();
    }
    subscribe(listener) {
        return this.inner.subscribe(listener);
    }
    subscribeLocalUpdates(listener) {
        return this.inner.subscribeLocalUpdates(listener);
    }
}
LoroDoc.prototype.toJsonWithReplacer = function (replacer) {
    const processed = new Set();
    const doc = this;
    const m = (key, value) => {
        if (typeof value === "string") {
            if (value.startsWith("cid:") && isContainerId(value) && !processed.has(value)) {
                processed.add(value);
                const container = doc.getContainerById(value);
                if (container == null) {
                    throw new Error(`ContainerID not found: ${value}`);
                }
                const ans = replacer(key, container);
                if (ans === container) {
                    const ans = container.getShallowValue();
                    if (typeof ans === "object") {
                        return run(ans);
                    }
                    return ans;
                }
                if (isContainer(ans)) {
                    throw new Error("Using new container is not allowed in toJsonWithReplacer");
                }
                if (typeof ans === "object" && ans != null) {
                    return run(ans);
                }
                return ans;
            }
        }
        if (typeof value === "object" && value != null) {
            return run(value);
        }
        const ans = replacer(key, value);
        if (isContainer(ans)) {
            throw new Error("Using new container is not allowed in toJsonWithReplacer");
        }
        return ans;
    };
    const run = (layer) => {
        if (Array.isArray(layer)) {
            return layer
                .map((item, index) => {
                return m(index, item);
            })
                .filter((item) => item !== undefined);
        }
        const result = {};
        for (const [key, value] of Object.entries(layer)) {
            const ans = m(key, value);
            if (ans !== undefined) {
                result[key] = ans;
            }
        }
        return result;
    };
    const layer = doc.getShallowValue();
    return run(layer);
};
function idStrToId(idStr) {
    const [counter, peer] = idStr.split("@");
    return {
        counter: parseInt(counter),
        peer: peer,
    };
}
const CALL_PENDING_EVENTS_WRAPPED = Symbol("loro.callPendingEventsWrapped");
let pendingFlagBox;
function flushPendingEvents() {
    if (pendingFlagBox === undefined) {
        pendingFlagBox = LoroDoc._pendingFlagBox();
    }
    if (pendingFlagBox.active) {
        callPendingEvents();
    }
}
function decorateMethod(prototype, method) {
    const descriptor = Object.getOwnPropertyDescriptor(prototype, method);
    if (!descriptor || typeof descriptor.value !== "function") {
        return;
    }
    const original = descriptor.value;
    if (original[CALL_PENDING_EVENTS_WRAPPED]) {
        return;
    }
    const wrapped = function (a, b, c) {
        let result;
        try {
            switch (arguments.length) {
                case 0:
                    result = original.call(this);
                    break;
                case 1:
                    result = original.call(this, a);
                    break;
                case 2:
                    result = original.call(this, a, b);
                    break;
                case 3:
                    result = original.call(this, a, b, c);
                    break;
                default:
                    result = Reflect.apply(original, this, arguments);
            }
            return result;
        }
        finally {
            if (result && typeof result.then === "function") {
                result.finally(() => {
                    flushPendingEvents();
                });
            }
            else {
                flushPendingEvents();
            }
        }
    };
    wrapped[CALL_PENDING_EVENTS_WRAPPED] = true;
    Object.defineProperty(prototype, method, {
        ...descriptor,
        value: wrapped,
    });
}
// Fast-path wrappers for hot WASM methods that otherwise pay extra FFI/serde overhead.
{
    const origCommit = LoroDoc.prototype.commit;
    const fastCommit = function (options) {
        try {
            if (options == null) {
                this._commitNoOpts();
            }
            else {
                origCommit.call(this, options);
            }
        }
        finally {
            flushPendingEvents();
        }
    };
    fastCommit[CALL_PENDING_EVENTS_WRAPPED] = true;
    LoroDoc.prototype.commit = fastCommit;
    const origTextInsert = LoroText.prototype.insert;
    LoroText.prototype.insert = function (index, content) {
        if (typeof content === "string" && content.length === 1) {
            const code = content.charCodeAt(0);
            if (code < 0xd800 || code > 0xdfff) {
                return this._insertCodeUnit(index, code);
            }
        }
        return origTextInsert.call(this, index, content);
    };
    const BIGINT_ZERO = typeof BigInt === "function" ? BigInt(0) : null;
    const BIGINT_U32_MAX = typeof BigInt === "function" ? BigInt(0xffffffff) : null;
    function toFastU32(v) {
        if (typeof v === "number") {
            return Number.isInteger(v) && v >= 0 && v <= 0xffffffff ? v : -1;
        }
        if (typeof v === "bigint" &&
            BIGINT_ZERO !== null &&
            BIGINT_U32_MAX !== null &&
            v >= BIGINT_ZERO &&
            v <= BIGINT_U32_MAX) {
            return Number(v);
        }
        return -1;
    }
    function buildFallbackRange(range, startRaw) {
        const synthetic = Object.create(null);
        if (startRaw !== undefined || "start" in range) {
            synthetic.start = startRaw;
        }
        else {
            const endRaw = range.end;
            if (endRaw !== undefined || "end" in range) {
                synthetic.end = endRaw;
            }
        }
        return synthetic;
    }
    function callWithFastRange(target, range, key, value, hasValue, origMethod) {
        if (range != null && typeof range === "object" && typeof key === "string") {
            const startRaw = range.start;
            const start = toFastU32(startRaw);
            if (start >= 0) {
                const endRaw = range.end;
                const end = toFastU32(endRaw);
                if (end >= 0) {
                    return hasValue
                        ? target._markRange(start, end, key, value)
                        : target._unmarkRange(start, end, key);
                }
                const synthetic = Object.create(null);
                synthetic.start = start;
                if (endRaw !== undefined || "end" in range) {
                    synthetic.end = endRaw;
                }
                return hasValue
                    ? origMethod.call(target, synthetic, key, value)
                    : origMethod.call(target, synthetic, key);
            }
            const fallback = buildFallbackRange(range, startRaw);
            return hasValue
                ? origMethod.call(target, fallback, key, value)
                : origMethod.call(target, fallback, key);
        }
        return hasValue
            ? origMethod.call(target, range, key, value)
            : origMethod.call(target, range, key);
    }
    const origTextMark = LoroText.prototype.mark;
    LoroText.prototype.mark = function (range, key, value) {
        return callWithFastRange(this, range, key, value, true, origTextMark);
    };
    const origTextUnmark = LoroText.prototype.unmark;
    LoroText.prototype.unmark = function (range, key) {
        return callWithFastRange(this, range, key, undefined, false, origTextUnmark);
    };
}
function decorateMethods(prototype, methods) {
    for (const method of methods) {
        decorateMethod(prototype, method);
    }
}
decorateMethods(LoroDoc.prototype, [
    "setDetachedEditing",
    "attach",
    "detach",
    "fork",
    "forkAt",
    "checkoutToLatest",
    "checkout",
    "commit",
    "tryCommit",
    "getCursorPos",
    "revertTo",
    "export",
    "exportJsonUpdates",
    "exportJsonInIdSpan",
    "importJsonUpdates",
    "import",
    "importUpdateBatch",
    "importBatch",
    "importBatchDetailed",
    "travelChangeAncestors",
    "getChangedContainersIn",
    "diff",
    "applyDiff",
    "setPeerId",
    "compactChangeStore",
]);
decorateMethods(EphemeralStoreWasm.prototype, [
    "set",
    "delete",
    "apply",
    "removeOutdated",
]);
decorateMethods(UndoManager.prototype, ["undo", "redo"]);

export { Awareness, EphemeralStore, Loro, getType, idStrToId, isContainer, isContainerId, newContainerID, newRootContainerID };
// loro-explicit-wasm-reexports
export {
  AwarenessWasm,
  ChangeModifier,
  Cursor,
  EphemeralStoreWasm,
  LORO_VERSION,
  LoroCounter,
  LoroDoc,
  LoroList,
  LoroMap,
  LoroMovableList,
  LoroText,
  LoroTree,
  LoroTreeNode,
  UndoManager,
  VersionVector,
  callPendingEvents,
  decodeFrontiers,
  decodeImportBlobMeta,
  encodeFrontiers,
  getGlobalMemoryBudget,
  globalMemoryStats,
  initSync,
  isValidContainerId,
  reclaimGlobalMemory,
  redactJsonUpdates,
  run,
  setDebug,
  setGlobalMemoryBudget,
  tryReclaimGlobalToBudget,
} from "./loro_wasm.js";
//# sourceMappingURL=index.js.map

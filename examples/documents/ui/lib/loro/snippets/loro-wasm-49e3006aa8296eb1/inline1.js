
const ownDescriptor = Object.getOwnPropertyDescriptor;
const define = Object.defineProperty;
export function newVectorRegistry() {
    const ids = new WeakMap();
    const ownerKey = Symbol();
    let destroy;

    function proxyOwner(value) {
        // Vue wraps object-valued reads. An own descriptor still points
        // directly at the original wrapper, even through nested proxies.
        const owner = ownDescriptor(value, ownerKey)?.value;
        if (!ids.has(owner)) return;

        // A copied descriptor must not be enough. A forwarding proxy sees
        // a fresh value on the same object. Reuse the slot on sealed objects.
        const probe = Symbol();
        define(owner, ownerKey, { value: probe });
        try {
            if (ownDescriptor(value, ownerKey)?.value === probe) return owner;
        } finally {
            define(owner, ownerKey, { value: owner });
        }
    }
    function destroyAsOwner() {
        // wasm-bindgen must unregister the exact same finalization token.
        const owner = ids.has(this) ? this : proxyOwner(this);
        if (!owner) throw new TypeError('Expected a VersionVector');
        return destroy.call(owner);
    }
    return {
        register(wrapper, id) {
            destroy ??= wrapper.__destroy_into_raw;
            define(wrapper, ownerKey, { value: wrapper, writable: true });
            // A proxy may wrap methods even on a sealed vector. Its get trap
            // can return a different function only if the slot stays writable.
            define(wrapper, '__destroy_into_raw', { value: destroyAsOwner, writable: true });
            ids.set(wrapper, id);
        },
        lookup(value) {
            return ids.get(value) ?? ids.get(proxyOwner(value));
        }
    };
}

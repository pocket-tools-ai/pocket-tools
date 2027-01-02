
const ImportStatusMap = Map;
const setImportStatus = Function.call.bind(Map.prototype.set);
export function setImportRange(map, peer, start, end) {
    // wasm-bindgen passes u64 as a BigInt. Keep the full ID for the string key.
    setImportStatus(map, `${peer}`, { start, end });
}
export function singlePeerImportStatus(peer, start, end) {
    const success = new ImportStatusMap();
    setImportRange(success, peer, start, end);
    return { success, pending: null };
}
export function isArrayChecked(value) { return Array.isArray(value); }
export function isUint8ArrayChecked(value) { return value instanceof Uint8Array; }
export function isMapChecked(value) { return value instanceof Map; }
export function arrayLen(arr) { return arr.length >>> 0; }
export function objectEntries(obj) { return Object.entries(obj); }
export function mapEntries(map) { return Array.from(map.entries()); }
export function hasOwnSymbols(obj) { return Object.getOwnPropertySymbols(obj).length > 0; }

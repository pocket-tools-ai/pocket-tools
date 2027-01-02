
const charCodeAt = Function.call.bind(String.prototype.charCodeAt);
export function shortTextCodeUnit(text) {
    if (typeof text !== 'string') return -1;
    if (text.length === 0) return -2;
    if (text.length === 1) return charCodeAt(text, 0);
    return text.length <= 42 ? -3 : -1;
}
let shortTextEncoder;
export function encodeShortText(text, target) {
    // All UTF-16 sequences up to 42 units fit in 128 UTF-8 bytes.
    try {
        if (typeof TextEncoder !== 'function') return -1;
        shortTextEncoder ??= new TextEncoder();
        if (typeof shortTextEncoder.encodeInto !== 'function') return -1;
        return shortTextEncoder.encodeInto(text, target).written;
    } catch {
        return -1;
    }
}
const pendingFlag = { active: false };
export function getPendingFlagBox() {
    return pendingFlag;
}
export function setPendingFlag(active) {
    pendingFlag.active = active;
}
export function schedulePendingCheck(onCheck) {
    pendingFlag.active = true;
    Promise.resolve(null).then(() => {
        if (!onCheck()) {
            pendingFlag.active = false;
        }
    });
}
export function copyBytesToJs(bytes) {
    return bytes.slice();
}
export function makeTreeNodeObj(id, parent, index, fractionalIndex, meta, children) {
    return { id, parent, index, fractionalIndex, meta, children };
}

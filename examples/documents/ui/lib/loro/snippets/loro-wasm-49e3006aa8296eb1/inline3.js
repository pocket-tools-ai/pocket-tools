
const U8 = Uint8Array, AB = ArrayBuffer;
const call = method => Function.prototype.call.bind(method);
const copy = call(U8.prototype.set);
const getter = (proto, key) => call(Object.getOwnPropertyDescriptor(proto, key).get);
const ta = Object.getPrototypeOf(U8.prototype);
const tag = getter(ta, Symbol.toStringTag), buffer = getter(ta, 'buffer');
const length = getter(ta, 'byteLength'), offset = getter(ta, 'byteOffset');
const size = getter(AB.prototype, 'byteLength');
const linearBuffer = getter(WebAssembly.Memory.prototype, 'buffer');
const take = AB.prototype.transferToFixedLength && call(AB.prototype.transferToFixedLength);
// The old Vec<u8> binding also accepted JS arrays and numeric typed arrays.
// Normalize once on the copying API: return an ArrayBuffer when `>= minPaged`
// (reusing the freshly normalized buffer without a second copy), or a
// Uint8Array for small snapshots.
export function snapshotAuto(input, minPaged) {
  const fresh = tag(input) !== 'Uint8Array';
  const view = fresh ? U8.from(input) : input;
  const n = length(view);
  if (n > 0xffffffff) throw new RangeError('snapshot exceeds 32-bit offset range');
  if (n >= minPaged) return fresh ? buffer(view) : buffer(new U8(view));
  return view;
}
export function snapshotCopy(input, transfer) {
  if (tag(input) !== 'Uint8Array') throw new TypeError('expected a Uint8Array snapshot');
  const n = length(input);
  if (n > 0xffffffff) throw new RangeError('snapshot exceeds 32-bit offset range');
  if (!transfer) return buffer(new U8(input));
  const b = buffer(input);
  if (!take || offset(input) !== 0 || n !== size(b)) {
    throw new TypeError('expected a whole, transferable ArrayBuffer');
  }
  return take(b);
}
export function snapshotStore(memory, src, n) {
  return buffer(new U8(new U8(linearBuffer(memory), src, n)));
}
export function snapshotRead(buffer, offset, length, memory, dest) {
  copy(new U8(linearBuffer(memory), dest, length), new U8(buffer, offset, length));
}
export function snapshotNormalizeView(input) {
  const view = tag(input) === 'Uint8Array' ? input : new U8(input);
  const n = length(view);
  if (n > 0xffffffff) throw new RangeError('input exceeds 32-bit offset range');
  return view;
}
export function snapshotViewLen(view) {
  return length(view);
}
export function snapshotReadView(view, len, memory, dest) {
  copy(
    new U8(linearBuffer(memory), dest, len),
    new U8(buffer(view), offset(view), len),
  );
}

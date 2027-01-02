
const put = Object.defineProperty, isArray = Array.isArray, keys = Object.keys;
const U8 = Uint8Array, A = Array, noProto = Object.setPrototypeOf;
const slice = Function.prototype.call.bind(A.prototype.slice);
class Link { value = null; kind = 0; first = null; visiting = false; live = false; }
export function takeMark(link) {
  const live = link.live;
  link.live = false;
  return live;
}
export function newLink() { return new Link(); }

export function privateArray(n) {
  // Private templates are not instances of a user-supplied array species.
  // A null prototype also keeps inherited setters out of the work stack.
  return noProto(new A(n), null);
}
export function hiddenWrite(target, key, value) {
  put(target, key, {__proto__:null, value, enumerable:true, writable:true, configurable:true});
}
export function hiddenIndex(target, index, value) {
  put(target, index, {__proto__:null, value, enumerable:true, writable:true, configurable:true});
}
// A link retains only a shallow template and the locations of mutable
// children. Primitive strings may be shared. Never share mutable values
// with a caller. Both traversals are iterative for arbitrarily deep data.
export function setLink(link, value) {
  if (value instanceof Link) throw new Error('nested Link passed to setLink');
  let pending, depth = 0;
  link.value = value;
  for (;;) {
    link.first = null;
    const x = link.value;
    if (x === null || typeof x !== 'object') {
      link.kind = 0;
    } else if (x instanceof U8) {
      link.kind = 1;
    } else {
      const array = isArray(x), own = array ? null : keys(x);
      link.kind = array ? 2 : 3;
      for (let i = (array ? x.length : own.length) - 1; i >= 0; i--) {
        const key = array ? i : own[i];
        let child = x[key];
        if (child === null || typeof child !== 'object') continue;
        if (!(child instanceof Link)) {
          const nested = new Link();
          nested.value = child;
          (pending ??= privateArray(0))[depth++] = nested;
          child = nested;
        }
        link.first = {key, child, next: link.first};
        x[key] = null;
      }
    }
    if (!depth) break;
    link = pending[--depth];
  }
}
// Slicing a null-prototype array takes the generic path in JS engines.
// Literal slots are own data properties even if the caller has installed
// setters on Array.prototype. Keep slice for longer arrays and deep lists.
function copyArray(x) {
  switch (x.length) {
    case 0: return [];
    case 1: return [x[0]];
    case 2: return [x[0], x[1]];
    case 3: return [x[0], x[1], x[2]];
    case 4: return [x[0], x[1], x[2], x[3]];
    default: return slice(x);
  }
}
export function materialize(root, mark) {
  // A single-container read starts directly at its private link.
  const start = root instanceof Link ? root : new Link();
  if (start === root) {
    if (mark) start.live = true;
  } else {
    setLink(start, root);
  }
  const stack = privateArray(0);
  let depth = 0;
  function copy(cell) {
    if (cell.kind === 0) return cell.value;
    if (cell.kind === 1) return new U8(cell.value);
    // Keep the common leaf copy free of stack work. The separate spread
    // sites also let JS engines specialize for different object shapes.
    if (!cell.first) return cell.kind === 2 ? copyArray(cell.value) : {...cell.value};
    if (cell.visiting) throw new Error('cyclic Loro container value');
    cell.visiting = true;
    const out = cell.kind === 2 ? copyArray(cell.value) : {...cell.value};
    const frame = stack[depth] ??= {cell:null, out:null, edge:null};
    frame.out = out;
    frame.cell = cell;
    frame.edge = cell.first;
    depth++;
    return out;
  }
  try {
    const result = copy(start);
    while (depth) {
      const frame = stack[depth - 1], edge = frame.edge;
      if (edge) {
        frame.edge = edge.next;
        if (mark) edge.child.live = true;
        // All keys are own, writable data properties, including __proto__.
        frame.out[edge.key] = edge.child.kind === 0 ? edge.child.value : copy(edge.child);
      } else {
        frame.cell.visiting = false;
        depth--;
      }
    }
    return result;
  } finally {
    while (depth) stack[--depth].cell.visiting = false;
  }
}

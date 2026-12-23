// ../node_modules/.pnpm/signalium@4.1.0/node_modules/signalium/dist/esm/production/config-BhtwQYAN.js
var e = (e) => {
	setTimeout(() => {
		e();
	}, 0);
}, t = (e) => e(), n = 1e4, r = 2 ** 31 - 1;
Promise.resolve();
var i = (t) => {
	e(t);
}, a = (e) => {
	t(e);
}, o = () => n, s, c = (e) => {
	s = e;
}, l = () => s, u = (e, t) => e === t, d = () => !1, f = (e) => e === !1 ? d : e ?? u, p = 64;
function m(e) {
	for (let t of e.keys()) t.deref() === void 0 && e.delete(t);
	return Math.max(p, e.size * 2);
}
var ee = /* @__PURE__ */ Symbol.for("signalium.signal");
function te(e) {
	return typeof e == "object" && !!e && e[ee] === !0;
}
var ne = class {
	[ee] = !0;
	_value;
	_equals;
	_subs = /* @__PURE__ */ new Map();
	_subsPruneAt = p;
	_desc;
	_id;
	_listeners = null;
	constructor(e, t = (e, t) => e === t, n = "signal") {
		this._value = e, this._equals = t;
	}
	get value() {
		return this.consume(), this._value;
	}
	update(e) {
		this.value = e(this._value);
	}
	set value(e) {
		this._equals(e, this._value) || (this._value = e, this.notify());
	}
	consume() {
		let e = l();
		e !== void 0 && (this._subs.set(e.ref, e.computedCount), this._subs.size >= this._subsPruneAt && (this._subsPruneAt = m(this._subs)));
	}
	notify() {
		let { _subs: e } = this;
		for (let [t, n] of e.entries()) {
			let e = t.deref();
			e !== void 0 && n === e.computedCount && ve(e);
		}
		this._subs.clear(), this._subsPruneAt = p, he(this);
	}
	addListener(e) {
		let t = this._listeners;
		return t === null && (this._listeners = t = /* @__PURE__ */ new Set()), t.add(e), () => t.delete(e);
	}
};
function re(e) {
	let t = e._listeners;
	if (t !== null) for (let e of t) e();
}
function ie(e, t) {
	return new ne(e, t?.equals === !1 ? d : t?.equals ?? ((e, t) => e === t), t?.desc);
}
var ae = (e) => new ne(void 0, d, e?.desc);
function h(e) {
	let { watchCount: t } = e;
	if (e.watchCount = t + 1, pe(e), e._isActive) return;
	let n = e._isPausedHeld;
	e._isPausedHeld = !1;
	for (let t of e.deps.keys()) h(t), n && v(t);
	oe(e);
}
function g(e) {
	let { watchCount: t } = e, n = Math.max(t - 1, 0);
	e.watchCount = n, n === 0 && fe(e);
}
function oe(e) {
	pe(e), e._isActive = !0, bt(e) && F(e);
}
function _(e) {
	if (e.pausedCount++, !e._isActive && !e._isPausedHeld) {
		e._isPausedHeld = !0;
		for (let t of e.deps.keys()) _(t);
	}
}
function v(e) {
	return --e.pausedCount === 0 && e._isPausedHeld;
}
function y(e) {
	let t = e.pausedCount > 0;
	if (e._isActive) {
		e._isActive = !1, e._isPausedHeld = t;
		for (let n of e.deps.keys()) {
			t && n.pausedCount++;
			let e = Math.max(n.watchCount - 1, 0);
			n.watchCount = e, e === 0 && y(n);
		}
	} else if (e._isPausedHeld && !t) {
		e._isPausedHeld = !1;
		for (let t of e.deps.keys()) v(t) && y(t);
	} else return;
	bt(e) && e._value?.({ isPausing: t });
}
var b = /* @__PURE__ */ new Set(), x = [], S = /* @__PURE__ */ new Set(), C = /* @__PURE__ */ new Set(), se = [], ce = () => Promise.resolve(), w = null, T = (e) => {
	if (w) return;
	let t;
	w = {
		promise: new Promise((e) => t = e),
		resolve: t
	}, i(ge);
}, le = (e) => {
	b.add(e), T();
}, ue = (e) => {
	b.delete(e);
}, de = (e) => {
	x.push(e), T();
}, fe = (e) => {
	S.add(e), T();
}, pe = (e) => {
	S.delete(e);
}, me = (e) => {
	C.add(e), T();
}, he = (e) => {
	se.push(e), T();
}, ge = async () => {
	let e = w;
	if (e) {
		for (; x.length > 0 || b.size > 0;) {
			let e = x;
			x = [];
			for (let t of e) F(t);
			let t = b;
			b = /* @__PURE__ */ new Set();
			for (let e of t) Le(e);
			await ce();
		}
		w = null, a(() => {
			for (let e of C) e._releasePausedHold();
			C.clear();
			for (let e of S) y(e);
			S.clear();
			for (let e of se) e instanceof vt ? yt(e) : re(e);
			se = [];
		}), e.resolve();
	}
}, _e = async () => {
	for (; w;) await w.promise;
};
function ve(e) {
	let t = e._state;
	t !== 2 && (e._state = 2, t < 3 && E(e));
}
function E(e) {
	if (l() === e) throw Error("A signal was dirtied after it was consumed by the current function. This can cause race conditions and infinite rerenders and is not allowed.");
	bt(e) ? e.watchCount > 0 && de(e) : (e._isListener && e.watchCount > 0 && le(e), D(e.subs), e.subs.clear(), e.subsPruneAt = p);
}
function D(e) {
	for (let [t, n] of e) {
		let e = t.deref();
		if (e === void 0 || e.computedCount !== n.consumedAt) continue;
		let r = e._state;
		switch (r) {
			case 0:
				e._state = 3, e.dirtyHead = n, n.nextDirty = void 0, E(e);
				break;
			case 1:
			case 3:
			case 4: {
				let t = e.dirtyHead, i = n.ord;
				if (t.ord > i) e.dirtyHead = n, n.nextDirty = t, (r === 1 || r === 4) && (e._state = 3, E(e));
				else {
					let e = t.nextDirty;
					for (; e !== void 0 && e.ord < i;) t = e, e = t.nextDirty;
					n.nextDirty = e, t.nextDirty = n;
				}
				break;
			}
		}
	}
}
var ye = 0, be = class {
	type;
	dep;
	ord;
	updatedAt;
	consumedAt;
	nextDirty;
	constructor(e, t, n, r) {
		this.type = e, this.dep = t, this.ord = ye++, this.updatedAt = n, this.consumedAt = r, this.nextDirty = void 0;
	}
};
function xe(e, t, n, r, i) {
	return e === void 0 ? new be(t, n, r, i) : (e.ord = ye++, e.updatedAt = r, e.consumedAt = i, e.nextDirty = void 0, e);
}
function Se(e, t) {
	let n = e.dirtyHead;
	if (n === void 0) return;
	if (n.dep === t) return e.dirtyHead = n.nextDirty, n;
	let r = n.nextDirty;
	for (; r !== void 0;) {
		if (r.dep === t) return n.nextDirty = r.nextDirty, r;
		n = r, r = n.nextDirty;
	}
}
var Ce = (function* () {})().constructor;
function we(e) {
	return e.constructor === Ce;
}
function O(e) {
	return e.constructor === Promise;
}
function Te(e, t) {
	function n(e) {
		return typeof e == "object" && e && (O(e) || N(e)) ? e : Promise.resolve(e);
	}
	return new Promise((r, i) => {
		function a(e, a) {
			let o = l();
			try {
				c(t);
				let i = e(a);
				i.done ? r(i.value) : n(i.value).then(u, d);
			} catch (e) {
				i(e);
			} finally {
				c(o);
			}
		}
		let o = e.next.bind(e), s = e.throw.bind(e);
		function u(e) {
			a(o, e);
		}
		function d(e) {
			a(s, e);
		}
		a(o);
	});
}
function Ee(e, t) {
	function n(e) {
		return typeof e == "object" && e && (O(e) || N(e)) ? e : Promise.resolve(e);
	}
	return new Promise((r, i) => {
		function a(e, a) {
			let o = jt();
			try {
				J(t);
				let i = e(a);
				i.done ? r(i.value) : n(i.value).then(c, l);
			} catch (e) {
				i(e);
			} finally {
				J(o);
			}
		}
		let o = e.next.bind(e), s = e.throw.bind(e);
		function c(e) {
			a(o, e);
		}
		function l(e) {
			a(s, e);
		}
		a(o);
	});
}
var k = void 0, De = class {
	scope;
	deps;
	_callbacks;
	fn;
	constructor(e, t, n) {
		this.deps = n, this.scope = t, this.setFn(e);
	}
	get callbacks() {
		return this._callbacks ??= [];
	}
	setFn(e) {
		this.fn = ((...t) => {
			let n = this.scope, r = jt(), i = k;
			try {
				k = this, J(n);
				let r = e(...t);
				return typeof r == "object" && r && we(r) ? Ee(r, n) : r;
			} finally {
				k = i, J(r);
			}
		});
	}
};
function Oe(e, t, n) {
	return new De(e, t, n);
}
function ke(e, t, n) {
	let r;
	if (k !== void 0) r = k.callbacks;
	else {
		let e = l();
		if (e === void 0) throw Error("callback must be used within a reactive function, component, or nested callback");
		r = e.callbacks ??= [];
	}
	let i = r[t];
	return i === void 0 ? i = r[t] = Oe(e, Y(), n) : n && i.deps?.findIndex((e, t) => e !== n[t]) !== -1 && (i.setFn(e), i.deps = n), i.fn;
}
var A = Array.from;
function Ae(e) {
	return typeof e == "object" && !!e && typeof e.then == "function";
}
function j(e, t, n) {
	Ae(e) ? e.then(t, n) : t(e);
}
var M = class e {
	_value = void 0;
	_error = void 0;
	_flags = 1;
	_signal = void 0;
	_equals = u;
	_promise;
	_pending = [];
	_stateSubs = /* @__PURE__ */ new Map();
	_stateSubsPruneAt = p;
	_awaitSubs = /* @__PURE__ */ new Map();
	_awaitSubsPruneAt = p;
	_updatedCount = 0;
	_version = ie(0);
	run = void 0;
	constructor(e) {
		if (e) {
			let t = (e) => {
				e && typeof e.then == "function" ? this._setPromise(e) : this._setValue(e);
			}, n = (e) => {
				this._setError(e);
			};
			try {
				e(t, n);
			} catch (e) {
				n(e);
			}
		}
	}
	static all(t) {
		let n = new e(), r = A(t), i = r.length;
		if (i === 0) return n._setValue([]), n;
		let a = Array(i), o = i, s = !1, c = (e) => (t) => {
			s || (a[e] = t, --o === 0 && n._setValue(a));
		}, l = (e) => {
			s || (s = !0, n._setError(e));
		};
		for (let e = 0; e < i; e++) j(r[e], c(e), l);
		return n;
	}
	static race(t) {
		let n = new e(), r = A(t), i = r.length;
		if (i === 0) return n;
		let a = !1, o = (e) => {
			a || (a = !0, n._setValue(e));
		}, s = (e) => {
			a || (a = !0, n._setError(e));
		};
		for (let e = 0; e < i; e++) j(r[e], o, s);
		return n;
	}
	static any(t) {
		let n = new e(), r = A(t), i = r.length;
		if (i === 0) return n._setError(AggregateError([], "No promises were provided to ReactivePromise.any")), n;
		let a = i, o = Array(i), s = !1, c = (e) => {
			s || (s = !0, n._setValue(e));
		}, l = (e) => (t) => {
			s || (o[e] = t, --a === 0 && n._setError(AggregateError(o, "All promises were rejected in ReactivePromise.any")));
		};
		for (let e = 0; e < i; e++) j(r[e], c, l(e));
		return n;
	}
	static allSettled(t) {
		let n = new e(), r = A(t), i = r.length;
		if (i === 0) return n._setValue([]), n;
		let a = Array(i), o = i, s = (e) => (t) => {
			a[e] = {
				status: "fulfilled",
				value: t
			}, --o === 0 && n._setValue(a);
		}, c = (e) => (t) => {
			a[e] = {
				status: "rejected",
				reason: t
			}, --o === 0 && n._setValue(a);
		};
		for (let e = 0; e < i; e++) j(r[e], s(e), c(e));
		return n;
	}
	static resolve(t) {
		return t instanceof e ? t : new e((e) => e(t));
	}
	static reject(t) {
		return new e((e, n) => n(t));
	}
	static withResolvers() {
		let t = new e();
		return t._equals = u, t._initFlags(1), {
			promise: t,
			resolve: (e) => {
				e && typeof e.then == "function" ? t._setPromise(e) : t._setValue(e);
			},
			reject: (e) => {
				t._setError(e);
			}
		};
	}
	_initFlags(e) {
		this._flags = e;
	}
	_consumeFlags(e) {
		let t = l();
		if (t === void 0) return;
		this._flags & 128 && this._connect();
		let n = t.ref, r = this._stateSubs, i = r.get(n) ?? 0;
		r.set(n, i | e), r.size >= this._stateSubsPruneAt && (this._stateSubsPruneAt = m(r));
	}
	_connect() {
		let e = this._signal, t = l();
		if (t !== e) {
			if (t !== void 0 && !t._isActive) {
				let { ref: n, computedCount: r, deps: i } = t, a = i.get(e);
				if (a?.consumedAt !== r) {
					a === void 0 && t._isPausedHeld && _(e);
					let o = xe(a, 0, e, e.updatedCount, r);
					e.subs.set(n, o), e.subs.size >= e.subsPruneAt && (e.subsPruneAt = m(e.subs)), i.set(e, o);
				}
			} else P(e);
		}
	}
	_setFlags(e, t = 0, n = 0) {
		let r = this._flags, i = r & ~t | e, a = r ^ i | n;
		if (this._flags = i, a === 0) return;
		a & 48 && this._updatedCount++;
		let o = this._stateSubs;
		for (let [e, t] of o) if ((t & a) !== 0) {
			let t = e.deref();
			t && ve(t), o.delete(e);
		}
		this._stateSubsPruneAt = p, this._version.update((e) => e + 1);
	}
	_getPending() {
		return !!(this._flags & 1);
	}
	_setPending() {
		return this._getPending() ? this._awaitSubs : (this._setFlags(1), D(this._awaitSubs), this._awaitSubs = /* @__PURE__ */ new Map());
	}
	_clearPending() {
		this._flags & 2 ? this._setError(this._error) : this._setValue(this._value);
	}
	async _setPromise(e) {
		this._promise = e;
		let t = this._flags, n = this._awaitSubs;
		try {
			t & 1 || (n = this._setPending());
			let r = await e;
			if (e !== this._promise) return;
			this._setValue(r, n);
		} catch (t) {
			if (e !== this._promise) return;
			this._setError(t, n);
		}
	}
	_setValue(e, t = this._awaitSubs) {
		let n = this._flags, r = this._value, i = 0;
		n & 8 && this._equals(r, e) !== !1 || (this._value = r = e, i = 16), n & 2 && (i = 32, this._error = void 0), n & 1 ? this._scheduleSubs(t, i !== 0) : i !== 0 && D(t), this._awaitSubs = t = /* @__PURE__ */ new Map(), this._awaitSubsPruneAt = p, this._setFlags(12, 3, i);
		let a = this._pending;
		this._pending = [];
		let o = this._updatedCount;
		for (let { ref: e, edge: n, resolve: i } of a) i?.(r), e !== void 0 && (n.updatedAt = o, t.set(e, n));
		let s = this._signal;
		s !== void 0 && I(s);
	}
	_setError(e, t = this._awaitSubs) {
		let n = this._error, r = 0;
		n !== e && (this._error = n = e, r = 32), this._flags & 1 ? this._scheduleSubs(t, r !== 0) : r !== 0 && D(t), this._awaitSubs = t = /* @__PURE__ */ new Map(), this._awaitSubsPruneAt = p, this._setFlags(2, 5, r);
		let i = this._pending;
		this._pending = [];
		let a = this._updatedCount;
		for (let { ref: e, edge: r, reject: o } of i) o?.(n), e !== void 0 && (r.updatedAt = a, t.set(e, r));
		let o = this._signal;
		o !== void 0 && I(o);
	}
	_scheduleSubs(e, t) {
		let n = t ? 2 : 4;
		for (let t of e.keys()) {
			let e = t.deref();
			e !== void 0 && (e._state = n, de(e));
		}
	}
	get value() {
		return this._consumeFlags(16), this._value;
	}
	get error() {
		return this._consumeFlags(32), this._error;
	}
	get isPending() {
		return this._consumeFlags(1), !!(this._flags & 1);
	}
	get isRejected() {
		return this._consumeFlags(2), !!(this._flags & 2);
	}
	get isResolved() {
		return this._consumeFlags(4), !!(this._flags & 4);
	}
	get isReady() {
		return this._consumeFlags(8), !!(this._flags & 8);
	}
	get isSettled() {
		return this._consumeFlags(6), !!(this._flags & 6);
	}
	then(e, t) {
		let n = this._flags;
		return new Promise((r, i) => {
			let a, o, s = l();
			s !== void 0 && (n & 128 && (this._connect(), n = this._flags), a = s.ref, o = xe(this._awaitSubs.get(a) ?? Se(s, this), 1, this, this._updatedCount, s.computedCount));
			let c = e ? (t) => {
				try {
					r(e(t));
				} catch (e) {
					i(e);
				}
			} : r, u = t ? (e) => {
				try {
					r(t(e));
				} catch (e) {
					i(e);
				}
			} : i;
			if (n & 1) this._pending.push({
				ref: a,
				edge: o,
				resolve: c,
				reject: u
			});
			else if (n & 4 ? c(this._value) : n & 2 && u(this._error), a) {
				let e = this._awaitSubs;
				e.set(a, o), e.size >= this._awaitSubsPruneAt && (this._awaitSubsPruneAt = m(e));
			}
		});
	}
	catch(e) {
		return this.then(null, e);
	}
	finally(e) {
		return this.then((t) => (e?.(), t), (t) => {
			throw e?.(), t;
		});
	}
	get [Symbol.toStringTag]() {
		return "ReactivePromise";
	}
}, je = /* @__PURE__ */ new WeakSet();
function N(e) {
	return e instanceof M || je.has(e);
}
function Me(e, t) {
	let n = new M();
	return n._signal = t, n._equals = t.def.equals, n._initFlags(1), n._setPromise(e), n;
}
function Ne(e, t, n) {
	let r = new M(), i = !1, a, o, s = (e) => {
		if (!i && o === void 0) return;
		if (typeof a == "function") a();
		else if (a !== void 0) a.deactivate?.(e), e?.isPausing && (o = a);
		else if (o !== void 0 && !e?.isPausing) {
			let t = o;
			o = void 0, t.deactivate?.(e);
		}
		let t = r._signal;
		t.subs = /* @__PURE__ */ new Map(), t.subsPruneAt = p, t._state = 2, i = !1, a = void 0;
	}, c = {
		get isPending() {
			return !!(r._flags & 1);
		},
		get value() {
			return r._value;
		},
		set value(e) {
			r._setValue(e);
		},
		setPromise: (e) => {
			r._setPromise(e);
		},
		setError: (e) => {
			r._setError(e);
		}
	};
	return r._signal = G({
		compute: () => (i === !1 ? (o = void 0, a = e(c), i = !0) : typeof a == "function" || a === void 0 ? (a?.(), a = e(c)) : a.update?.(), s),
		equals: u,
		isRelay: !0,
		paramKey: n?.paramKey,
		id: n?.id,
		desc: n?.desc,
		tracer: void 0
	}, [], void 0, t), r._equals = f(n?.equals), r._initFlags(129), r;
}
function Pe(e, t, n) {
	let r = new M(), { fn: i } = Oe(e, t);
	r._equals = f(n?.equals), r._initFlags(64);
	let a = n?.throwIfRunning === !0;
	return r.run = ((...e) => {
		if (a && r._flags & 1) throw Error("Task is already running");
		return r._setPromise(i(...e)), r;
	}), r;
}
var Fe = M;
function P(e) {
	let t = l();
	if (t !== void 0) {
		let { ref: n, computedCount: r, deps: i } = t, a = i.get(e);
		if (a?.consumedAt !== r) {
			a === void 0 && t._isActive && h(e);
			let o = xe(a, 0, e, F(e), r);
			e.subs.set(n, o), e.subs.size >= e.subsPruneAt && (e.subsPruneAt = m(e.subs)), i.set(e, o), a === void 0 && t._isPausedHeld && _(e);
		} else {
			let t = F(e);
			a !== void 0 && (a.updatedAt = t);
		}
	} else F(e);
	return e._value;
}
function F(e) {
	let { ref: t, _state: n } = e;
	if (n < 2) return e.updatedCount;
	if (n >= 3) {
		let n = e.dirtyHead;
		for (; n !== void 0;) {
			if (n.type === 1) {
				let r = n.dep;
				if (r._getPending()) {
					let i = e._value;
					return r._awaitSubs.set(t, n), i._setPending(), e._state = 1, e.dirtyHead = n, e.updatedCount;
				}
				if (n.updatedAt === n.dep._updatedCount) r._awaitSubs.set(t, n);
				else {
					e.dirtyHead = n.nextDirty, e._state = 2;
					break;
				}
				n = n.nextDirty;
				continue;
			}
			let r = n.dep, i = F(r);
			if (r.subs.set(t, n), n.updatedAt !== i) {
				e.dirtyHead = n.nextDirty, e._state = 2;
				break;
			}
			n = n.nextDirty;
		}
	}
	let r = e._state;
	return r === 2 ? e._isLazy ? e.updatedCount++ : Ie(e) : r === 4 && e._value._clearPending(), e._state = 0, e.dirtyHead = void 0, e.updatedCount;
}
function Ie(e) {
	let t = l(), n = e.updatedCount, r = ++e.computedCount;
	try {
		c(e);
		let t = n !== 0, i = e._value, a = e.def.compute(...e.args), o = !1;
		typeof a == "object" && a && (we(a) ? (a = Te(a, e), o = !0) : O(a) && (o = !0)), o ? typeof i == "object" && i && N(i) ? i._setPromise(a) : (e._value = Me(a, e), e.updatedCount = n + 1) : (t && e.def.equals(i, a) || (e._value = a, e.updatedCount = e._isLazy ? n : n + 1), I(e, r));
	} finally {
		c(t);
	}
}
function I(e, t = e.computedCount) {
	let { ref: n, deps: r } = e;
	for (let [i, a] of r) a.consumedAt !== t && (e._isActive ? g(i) : e._isPausedHeld && v(i) && fe(i), i.subs.delete(n), r.delete(i), i._state < 2 && (i._state = 2));
}
function Le(e) {
	let t = e.listeners, n = F(e);
	return t !== null && t.updatedAt !== n && (t.updatedAt = n, he(e)), n;
}
var { log: Re, floor: ze, imul: L, abs: Be } = Math;
function R(e, t = 0) {
	let n = t ^ e.length, r = 0xcc9e2d51, i = 461845907, a = 0;
	for (; a + 2 <= e.length;) {
		let t = e.charCodeAt(a) & 65535 | (e.charCodeAt(a + 1) & 65535) << 16;
		t = L(t, r), t = t << 15 | t >>> 17, t = L(t, i), n ^= t, n = n << 13 | n >>> 19, n = L(n, 5) + 0xe6546b64, a += 2;
	}
	if (e.length & 1) {
		let t = e.charCodeAt(a) & 65535;
		t = L(t, r), t = t << 15 | t >>> 17, t = L(t, i), n ^= t;
	}
	return n ^= e.length, n ^= n >>> 16, n = L(n, 0x85ebca6b), n ^= n >>> 13, n = L(n, 0xc2b2ae35), n ^= n >>> 16, n >>> 0;
}
function Ve(e, t = 0) {
	let n = e < 0 ? t ^ 0x80000000 : t;
	e = Be(e);
	let r = e, i = 0xcc9e2d51, a = 461845907;
	for (; e >= 0xffffffff;) {
		let t = e | 0;
		e = ze(e / 4294967296), t = L(t, i), t = t << 15 | t >>> 17, t = L(t, a), n ^= t, n = n << 13 | n >>> 19, n = L(n, 5) + 0xe6546b64;
	}
	if (e > 0) {
		let t = e | 0;
		t = L(t, i), t = t << 15 | t >>> 17, t = L(t, a), n ^= t;
	}
	let o = r === 0 ? 1 : ze(Re(r) / Re(256)) + 1;
	return n ^= o, n ^= n >>> 16, n = L(n, 0x85ebca6b), n ^= n >>> 13, n = L(n, 0xc2b2ae35), n ^= n >>> 16, n >>> 0;
}
function He(e, t) {
	return t = L(t, 0xcc9e2d51), t = t << 15 | t >>> 17, t = L(t, 461845907), e ^= t, e = e << 13 | e >>> 19, L(e, 5) + 0xe6546b64 | 0;
}
function Ue(e, t) {
	return e ^= t, e ^= e >>> 16, e = L(e, 0x85ebca6b), e ^= e >>> 13, e = L(e, 0xc2b2ae35), e ^= e >>> 16, e >>> 0;
}
function z(e, t) {
	let n = et;
	for (let r of e) n = He(n, B(r, t));
	return Ue(n, e.length);
}
function We(e, t) {
	return Ge(e, Object.keys(e), t);
}
function Ge(e, t, n) {
	let r = tt;
	for (let i of t) r += L(B(i, n), 0x9e3779b9) ^ B(e[i], n);
	return r >>> 0;
}
function Ke(e, t) {
	let n = nt;
	for (let r of e) n += B(r, t);
	return n >>> 0;
}
function qe(e, t) {
	let n = rt;
	for (let [r, i] of e) n += L(B(r, t), 0x9e3779b9) ^ B(i, t);
	return n >>> 0;
}
function Je(e, t) {
	return Ve(e.getTime(), 14);
}
function Ye(e, t) {
	return (R(e.source + e.flags, 15) ^ e.lastIndex) >>> 0;
}
var Xe = R("undefined", 0), Ze = R("null", 1), Qe = R("true", 2), $e = R("false", 3), et = R("array", 7), tt = R("object", 8), nt = R("set", 13), rt = R("map", 12), it = Object.getPrototypeOf, at = /* @__PURE__ */ new Map([
	[Object.prototype, We],
	[Array.prototype, z],
	[Map.prototype, qe],
	[Set.prototype, Ke],
	[Date.prototype, Je],
	[RegExp.prototype, Ye]
]);
function B(e, t = []) {
	switch (typeof e) {
		case "undefined": return Xe;
		case "boolean": return e ? Qe : $e;
		case "number": return R(String(e), 4);
		case "string": return R(e, 5);
		case "bigint": return R(e.toString(), 6);
		case "object": {
			if (e === null) return Ze;
			let n = t.indexOf(e);
			if (n !== -1) return R(String(n), 11);
			let r = at.get(it(e));
			if (r) {
				t.push(e);
				let n = r(e, t);
				return t.pop(), n;
			}
			return lt(e);
		}
		case "function": return lt(e);
		case "symbol": return R(e.toString(), 10);
	}
}
var ot = /* @__PURE__ */ new WeakMap(), st = 1;
function ct() {
	return Ve(st++, 9);
}
function lt(e) {
	let t = ot.get(e);
	return t === void 0 && (t = ct(), ot.set(e, t)), t;
}
var ut = z([], []);
function dt(e, t) {
	let n = L(t.length > 0 ? z(t, []) : ut, 0xcc9e2d51);
	n = n << 15 | n >>> 17, n = L(n, 461845907);
	let r = e;
	return r ^= n, r = r << 13 | r >>> 19, L(r, 5) + 0xe6546b64 >>> 0;
}
var V = /* @__PURE__ */ new Set(), H = /* @__PURE__ */ new Set(), U, ft = /* @__PURE__ */ new Map();
function pt() {
	U = setTimeout(mt, o()), U.unref?.();
}
function mt() {
	U = void 0;
	let e = H;
	for (let t of e) t._releaseLease();
	e.clear(), H = V, V = e, H.size > 0 && pt();
}
function ht(e) {
	ft.delete(e) || H.delete(e), V.add(e), U === void 0 && pt();
}
function gt(e) {
	!V.delete(e) && !H.delete(e) && ft.delete(e);
}
var _t = 0;
function W(e, t, n, r, i, a, o) {
	return {
		hash: ct(),
		compute: n,
		equals: f(r),
		isRelay: i,
		paramKey: a,
		tracer: void 0
	};
}
var vt = class {
	flags;
	scope = void 0;
	id = ++_t;
	subs = /* @__PURE__ */ new Map();
	subsPruneAt = p;
	deps = /* @__PURE__ */ new Map();
	ref = new WeakRef(this);
	dirtyHead = void 0;
	updatedCount = 0;
	computedCount = 0;
	watchCount = 0;
	pausedCount = 0;
	key;
	args;
	callbacks = void 0;
	_listeners = null;
	_value = void 0;
	tracerMeta;
	desc;
	def;
	constructor(e, t, n, r) {
		this.flags = (e.isRelay ? 8 : 0) | 2, this.scope = r, this.key = n, this.args = t, this.def = e, this.desc = e.desc;
	}
	get _state() {
		return this.flags & 7;
	}
	set _state(e) {
		this.flags = this.flags & -8 | e;
	}
	get _isListener() {
		return !!(this.flags & 16);
	}
	get _isActive() {
		return !!(this.flags & 32);
	}
	set _isActive(e) {
		e ? this.flags |= 32 : this.flags &= -33;
	}
	get _isPausedHeld() {
		return !!(this.flags & 1024);
	}
	set _isPausedHeld(e) {
		e ? this.flags |= 1024 : this.flags &= -1025;
	}
	get _isLeased() {
		return !!(this.flags & 128);
	}
	get _isLazy() {
		return !!(this.flags & 64);
	}
	set _isLazy(e) {
		e ? this.flags |= 64 : this.flags &= -65;
	}
	get listeners() {
		return this._listeners ??= {
			updatedAt: 0,
			current: /* @__PURE__ */ new Map(),
			pausedReaders: 0,
			cachedBoundAdd: this.addListener.bind(this)
		};
	}
	get value() {
		return P(this);
	}
	addListener(e, t) {
		let n = this.listeners, { current: r } = n;
		if (!r.has(e)) {
			let i = e;
			if (t?.skipInitial) {
				let t = !0;
				i = () => {
					t ? t = !1 : e();
				};
			}
			let a = this.flags;
			r.set(e, i);
			let o = n.pausedReaders < r.size;
			a & 16 ? a & 128 && (o || !(a & 256)) && (this.flags = a & -129, gt(this)) : this.flags = a | 16, o ? this._takeListenerWatch() : this._pauseListenerWatch(), this.watchCount > 0 && le(this);
		}
		return () => {
			if (r.has(e)) {
				if (r.delete(e), r.size === 0) {
					let e = this.flags;
					if (e & 128) return;
					ue(this), this.flags = e & -273, this._dropListenerHold(e), n.updatedAt = 0;
				} else n.pausedReaders >= r.size && this._pauseListenerWatch();
			}
		};
	}
	addListenerLazy(e = !0) {
		let t = this.flags;
		return t & 16 ? (t & 128 || e && !(t & 256)) && (e && this._takeListenerWatch(), this.flags |= 128, ht(this)) : (this.flags |= 144, e ? this._takeListenerWatch() : this._pauseWatch(), ht(this)), this.listeners.cachedBoundAdd;
	}
	_pauseWatch() {
		let e = this.flags;
		e & 256 ? (this.flags = e & -257 | 512, this.pausedCount++, g(this)) : (e & 528) == 16 && (this.flags = e | 512, _(this));
	}
	_resumeWatch() {
		this.flags & 16 && this._takeListenerWatch() && le(this);
	}
	_takeListenerWatch() {
		if (this.flags & 256) return !1;
		h(this);
		let e = this.flags;
		return this.flags = e & -513 | 256, e & 512 && v(this), !0;
	}
	_dropListenerHold(e) {
		e & 256 ? g(this) : e & 512 && me(this);
	}
	_releasePausedHold() {
		let e = this.flags;
		(e & 528) == 512 && (this.flags = e & -513, v(this) && y(this));
	}
	_addPausedReaders(e, t = !1) {
		this.listeners.pausedReaders += e, t ? queueMicrotask(() => this._reconcilePausedReaders()) : this._reconcilePausedReaders();
	}
	_reconcilePausedReaders() {
		let { current: e, pausedReaders: t } = this.listeners;
		e.size !== 0 && (t < e.size ? this._resumeWatch() : this._pauseListenerWatch());
	}
	_pauseListenerWatch() {
		this.flags & 128 || this._pauseWatch();
	}
	_releaseLease() {
		let e = this.flags;
		if (!(e & 128)) return;
		let t = this._listeners;
		t !== null && t.current.size > 0 ? (this.flags = e & -129, t.pausedReaders >= t.current.size && this._pauseWatch()) : (this.flags = e & -401, t !== null && (t.updatedAt = 0), ue(this), this._dropListenerHold(e));
	}
}, yt = (e) => {
	let { listeners: t } = e;
	if (t === null) return;
	let { current: n } = t;
	for (let e of n.values()) e();
}, bt = (e) => !!(e.flags & 8);
function G(e, t = [], n, r) {
	return new vt(e, t, n, r);
}
var xt;
function St(e) {
	xt = e;
}
var Ct = 0, wt = class {
	defaultValue;
	_key;
	_description;
	constructor(e, t) {
		this.defaultValue = e, this._description = t ?? `context:${Ct++}`, this._key = Symbol(this._description);
	}
}, Tt = (e, t) => new wt(e, t);
function Et(e, t) {
	let n = q, r = Y();
	try {
		return q = r.getChild(e), t();
	} finally {
		q = n;
	}
}
var Dt = (e) => {
	let t = q ?? l()?.scope;
	if (t === void 0) throw Error("getContext must be used within a reactive function, a withContext, or within a framework-specific context provider.");
	return t.getContext(e) ?? e.defaultValue;
}, K = class e {
	parentScope;
	constructor(e, t) {
		this.parentScope = t, this.contexts = Object.create(t?.contexts || null), this.setContexts(e);
	}
	contexts;
	children = /* @__PURE__ */ new Map();
	signals = /* @__PURE__ */ new Map();
	setContexts(e) {
		for (let [t, n] of e) this.contexts[t._key] = n, typeof n == "object" && n && X.set(n, this);
		this.signals.clear();
	}
	getChild(t) {
		let n = B(t), r = this.children.get(n);
		return r === void 0 && (r = new e(t, this), this.children.set(n, r)), r;
	}
	getContext(e) {
		let t = e;
		return this.contexts[t._key];
	}
	get(e, t) {
		let n = e.paramKey?.(...t), r = dt(e.hash, n ? [n] : t), i = this.signals.get(r)?.deref();
		return i === void 0 && (i = G(e, t, r, this), this.signals.set(r, i.ref)), i;
	}
}, Ot = new K([]);
function kt(e) {
	Ot.setContexts(e);
}
var At = () => {
	Ot = new K([]);
}, q, J = (e) => {
	q = e;
}, jt = () => q, Y = (e = Ot) => q ?? l()?.scope ?? xt?.() ?? e, X = /* @__PURE__ */ new WeakMap(), Z = /* @__PURE__ */ new WeakMap(), Mt = (e, t) => {
	if (Z.has(e)) throw Error("Object already has a scope owner, owners cannot be dynamic");
	Z.set(e, t);
}, Nt = (e) => {
	let t = Z.get(e);
	if (!t) throw Error("Object has no scope owner, reactiveMethod must be attached to an owned context object");
	let n = X.get(t) ?? Nt(t);
	return X.set(e, n), n;
}, Pt = (e) => {
	let t = X.get(e);
	return t ||= Nt(e), t;
}, Ft = /* @__PURE__ */ new WeakMap();
function It(e, t) {
	let n = Ft.get(e);
	if (!n) {
		let r = W(t?.id, t?.desc, e, t?.equals, !1, t?.paramKey), i = Y();
		n = [(...e) => Y(i).get(r, e).value, r], Ft.set(e, n);
	}
	return n;
}
function Lt(e, t) {
	return It(e, t)[0];
}
var Rt = (e, t, n) => {
	let r = W(n?.id, n?.desc, t, n?.equals, !1, n?.paramKey), i = (...t) => Pt(e).get(r, t).value;
	return Ft.set(i, [i, r]), i;
};
function zt(e, t) {
	return Ne(e, Y(), t);
}
var Bt = (e, t) => Pe(e, Y(), t);
function Q(e, t) {
	return G(W(t?.id, t?.desc, e, t?.equals, !1, void 0, t?.tracer), void 0, void 0, t?.isolate ? new K([]) : Y());
}
var Vt = (e, t) => G(W(t?.id, t?.desc, e, t?.equals, !1, void 0), void 0, void 0, t?.isolate ? new K([]) : Y()), Ht = Object.getPrototypeOf;
function Ut(e, t, n) {
	let r = Array.isArray(t) ? t : void 0, i = !r || r.length !== e.length, a = Array(e.length);
	for (let t = 0; t < e.length; t++) a[t] = n(e[t], r?.[t]), !i && a[t] !== r[t] && (i = !0);
	return i ? a : r;
}
function Wt(e, t, n) {
	let r = typeof t == "object" && t && !Array.isArray(t) ? t : void 0, i = Object.keys(e), a = !r || Object.keys(r).length !== i.length, o = {};
	for (let t = 0; t < i.length; t++) {
		let s = i[t];
		o[s] = n(e[s], r?.[s]), !a && o[s] !== r[s] && (a = !0);
	}
	return a ? o : r;
}
function Gt(e, t, n) {
	let r = typeof t == "object" && t ? t : void 0, i = n(e.value, r?.value), a = e.error, o = e.isPending, s = e.isRejected, c = e.isResolved, l = e.isReady, u = e.isSettled, d = e.run;
	return r && i === r.value && a === r.error && o === r.isPending && s === r.isRejected && c === r.isResolved && l === r.isReady && u === r.isSettled && d === r.run ? r : {
		value: i,
		error: a,
		isPending: o,
		isRejected: s,
		isResolved: c,
		isReady: l,
		isSettled: u,
		run: d
	};
}
function Kt(e, t, n) {
	let r = t instanceof Map ? t : void 0, i = !r || r.size !== e.size, a = /* @__PURE__ */ new Map();
	for (let [t, o] of e) {
		let e = n(o, r?.get(t));
		a.set(t, e), !i && e !== r.get(t) && (i = !0);
	}
	return i ? a : r;
}
function qt(e, t, n) {
	let r = t instanceof Set ? t : void 0, i = !r || r.size !== e.size, a = /* @__PURE__ */ new Set();
	for (let t of e) {
		let e = $(t, r?.has(t) ? t : void 0);
		a.add(e), !i && !r.has(e) && (i = !0);
	}
	return i ? a : r;
}
var Jt = /* @__PURE__ */ new Map([
	[Object.prototype, Wt],
	[Array.prototype, Ut],
	[Map.prototype, Kt],
	[Set.prototype, qt],
	[null, Wt]
]), Yt = /* @__PURE__ */ Symbol("signalium.snapshot.handler");
function $(e, t) {
	if (typeof e != "object" || !e) return e;
	if (N(e)) return Gt(e, t, $);
	let n = e[Yt];
	if (n !== void 0) return n(e, t, $);
	let r = Jt.get(Ht(e));
	return r === void 0 ? e : r(e, t, $);
}
// ../node_modules/.pnpm/signalium@4.1.0/node_modules/signalium/dist/esm/production/utils.js
var Xt = /* @__PURE__ */ new Set();
function Zt(e) {
	let t = Q(e);
	Xt.add(t);
	let n = () => {
		Xt.delete(t) && g(t);
	};
	try {
		h(t);
		let e = P(t);
		return typeof e == "object" && e && (N(e) || O(e)) ? e = e.finally(n) : n(), e;
	} catch (e) {
		throw n(), e;
	}
}
function Qt(e, t) {
	let n = t?.ttl;
	if (n !== void 0 && (typeof n != "number" || Number.isNaN(n) || n < 0)) throw RangeError(`signalium: retain() ttl must be a non-negative number of milliseconds, got ${String(n)}`);
	let i = Q(e), a = i.addListener($t), o, s = () => {
		o !== void 0 && (clearTimeout(o), o = void 0), a();
	};
	try {
		P(i);
	} catch (e) {
		throw s(), e;
	}
	return n !== void 0 && n !== 1e400 && (o = setTimeout(s, Math.min(n, r))), s;
}
var $t = () => {};
function en(e, t) {
	if (!N(t)) throw Error("forwardRelay: sourceRelay must be a ReactivePromise");
	if (t.isPending) {
		let n = t._promise;
		n && e.setPromise(n);
	} else if (t.isRejected) {
		let n = t.error;
		n !== void 0 && e.setError(n);
	} else if (t.isResolved && t.isReady) {
		let n = t.value;
		n !== void 0 && (e.value = n);
	}
}
export { Fe as ReactivePromise, ke as callback, At as clearGlobalContexts, Tt as context, en as forwardRelay, Dt as getContext, te as isSignal, ae as notifier, Lt as reactive, Rt as reactiveMethod, Vt as reactiveSignal, zt as relay, Qt as retain, kt as setGlobalContexts, St as setRequestScopeGetter, Mt as setScopeOwner, _e as settled, ie as signal, Bt as task, Zt as watchOnce, Q as watcher, Et as withContexts };

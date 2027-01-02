// Stand-in for the app's tool API: whoever is in the page's iframes shares one
// store, in memory, and the tool's own rules accept or refuse what is written.
// `top.sim` makes it go wrong, for tests: `{ delay, apart: count, clock: { marta: ms }, fails: (method, ...args) => boolean }`.
const address = new URLSearchParams(location.search);
export const readOnly = address.get('readOnly') === '1';
const who = readOnly ? null : (address.get('as') ?? 'me');
const shared = (top.shared ??= { ops: new Map(), members: new Map(), blobs: new Map(), newOps: new Set(), memberChanges: new Set(), heard: new Set(), mayReadIdentity: new Map(), offers: 0, count: 0 });
const sim = () => top.sim ?? {};

const copy = value => JSON.parse(JSON.stringify(value));
const wait = ms => new Promise(resolve => setTimeout(resolve, ms));
async function answering(method, ...args) {
	await wait(sim().delay ?? 0);
	if (sim().fails?.(method, ...args)) throw new Error(`${method} failed`);
}
const now = () => (Date.now() + (sim().clock?.[who] ?? 0)) * 1000 + (++shared.count % 1000);
const opsOf = topicId => shared.ops.get(topicId) ?? shared.ops.set(topicId, []).get(topicId);
const logOf = (topicId, logId) => opsOf(topicId).filter(op => op.logId === logId);
const typeOf = topicId => topicId.split('/')[0];
const reads = topicId => !shared.members.has(topicId) || shared.members.get(topicId).some(({ member }) => member === who);
// What someone no longer in a private topic had when they went: `{ [logId]: length }`.
const keptBy = topicId => shared.kept?.get(topicId)?.[who];
const mayManage = topicId => shared.members.get(topicId)?.some(({ member, access }) => member === who && access === 'manage');
const membersSeen = new Set();
const tellAll = (listeners, message) => setTimeout(() => listeners.forEach(listener => listener(copy(message))), 5);
const listen = (listeners, listener) => (listeners.add(listener), () => listeners.delete(listener));

export const offerApp = () => void shared.offers++;
export const showingRoute = route => (window.shownRoute = route);
export const manifest = async () => (await fetch('manifest.json')).json();
// ---- Only for the tests, to write what they need before they look ----

export async function createOperation(topicId, type, payload, { blobs = [] } = {}) {
	if (readOnly) {
		offerApp();
		throw new Error('only looking');
	}
	await answering('createOperation', topicId, type, payload);
	if (!reads(topicId)) throw new Error('not in this private topic');
	const op = copy({ author: who, type, payload, blobs, rules: 'rules' });
	const get = hash => {
		const { author, type, payload, blobs, rules } = opsOf(topicId).find(other => other.hash === hash) ?? {};
		if (!author) throw new Error(`no operation ${hash}`);
		return copy({ author, type, payload, blobs, rules });
	};
	const { validate } = await import(`./rules/topics/${typeOf(topicId)}/ops/${type}/validate.js`);
	if (validate(op, { get }) !== true) throw new Error(`the rules refuse ${type}`);
	const position = logOf(topicId, who).length;
	const hash = `hash${++shared.count}`;
	opsOf(topicId).push({ ...op, hash, timestamp: now(), logId: who, position });
	tellAll(shared.newOps, { topicId, logId: who, author: who, length: position + 1 });
	return hash;
}

export async function createSpace(topicType) {
	await answering('createSpace', topicType);
	const topicId = `${topicType}/space${++shared.count}`;
	shared.members.set(topicId, [{ member: who, access: 'manage' }]);
	return topicId;
}

export async function storeBlob(bytes, mime, { topic } = {}) {
	await answering('storeBlob', mime, topic);
	const stored = typeof bytes === 'string' ? Uint8Array.from(atob(bytes), character => character.charCodeAt()) : bytes;
	const blob = new Blob([stored], { type: mime });
	const digest = new Uint8Array(await crypto.subtle.digest('SHA-256', await blob.arrayBuffer()));
	const hash = [...digest].map(byte => byte.toString(16).padStart(2, '0')).join('');
	if (!shared.blobs.has(hash)) shared.blobs.set(hash, top.URL.createObjectURL(blob));
	(shared.bytes ??= new Map()).set(hash, btoa(Array.from(stored, byte => String.fromCharCode(byte)).join('')));
	return hash;
}

// ---- What the page has ----

export async function sendEphemeral(topicId, type, payload) {
	await answering('sendEphemeral', topicId, type, payload);
	const message = copy({ topicId, author: who, timestamp: now(), type, payload });
	setTimeout(() => shared.heard.forEach(hear => hear(message)), 60 + Math.random() * 40);
}
export const onEphemeral = (topicId, onMessage) =>
	listen(shared.heard, message => message.topicId === topicId && message.author !== who && onMessage(copy(message)));

export const blobUrl = hash => shared.blobs.get(hash) ?? '';

// Who each one is in the app, for the tools they allow: `top.identities` changes it.
function picture(from, to) {
	const canvas = Object.assign(document.createElement('canvas'), { width: 96, height: 96 });
	const pen = canvas.getContext('2d');
	const ground = pen.createLinearGradient(0, 0, 96, 96);
	ground.addColorStop(0, from);
	ground.addColorStop(1, to);
	pen.fillStyle = ground;
	pen.fillRect(0, 0, 96, 96);
	pen.fillStyle = '#ffe8d6';
	pen.arc(48, 38, 17, 0, Math.PI * 2);
	pen.ellipse(48, 92, 32, 30, 0, 0, Math.PI * 2);
	pen.fill();
	return canvas.toDataURL('image/jpeg').split(',')[1];
}
const identities = () => (top.identities ??= { marta: { name: 'Marta Puig', avatar: picture('#f97316', '#be185d') }, joan: { name: 'Joan' } });

// Stands for the app's own dialog.
const allowsIdentity = () =>
	new Promise(resolve => {
		const dialog = document.createElement('dialog');
		dialog.id = 'permission';
		dialog.style.cssText = 'border:0;border-radius:20px;padding:20px;width:270px;font:15px system-ui';
		dialog.innerHTML = '<p style="margin-top:0"><b>L’app pregunta:</b> pot aquesta eina saber com et dius i veure la teva foto?</p><button id="allow">Permet sempre</button> <button id="deny">No ho permetis</button>';
		dialog.addEventListener('click', ({ target }) => {
			if (!target.id || target === dialog) return;
			dialog.remove();
			resolve(target.id === 'allow');
		});
		document.body.append(dialog);
		dialog.showModal();
	});

// ---- Queries and mutations ----

const QUERY = /^queries\/([^/]+)\/index\.js$/;
const MUTATION = /^mutations\/([^/]+)\/index\.js$/;
const RULE = /^rules\/topics\/([^/]+)\/ops\/([^/]+)\/validate\.js$/;
const EXTERNAL = /^(.+)\/external-(?:queries|mutations)\/([^/]+)\.json$/;

// Their code is synchronous, so all of it is loaded before any runs.
let loading;
const loadedCode = () =>
	(loading ??= (async () => {
		const code = { queries: {}, mutations: {}, rules: {}, external: {} };
		const files = await (await fetch('__code.json')).json();
		await Promise.all(
			files.map(async file => {
				const [, query] = QUERY.exec(file) ?? [], [, mutation] = MUTATION.exec(file) ?? [];
				const [, topicType, type] = RULE.exec(file) ?? [], [, folder, name] = EXTERNAL.exec(file) ?? [];
				if (query) code.queries[query] = (await import(`./${file}`)).query;
				if (mutation) code.mutations[mutation] = (await import(`./${file}`)).mutate;
				if (topicType) code.rules[`${topicType}/${type}`] = (await import(`./${file}`)).validate;
				if (folder) code.external[`${folder}/${name}`] = await (await fetch(file)).json();
			}),
		);
		return code;
	})());

// As the app's, each operation after those its payload names.
function inOrder(ops) {
	const known = new Set(ops.map(({ hash }) => hash)), timeOf = new Map();
	const logs = Object.values(Object.groupBy(ops, ({ logId }) => logId)).map(log => ({ left: [...log], last: -Infinity }));
	for (let moved = true; moved; ) {
		moved = false;
		for (const log of logs) {
			while (log.left.length > 0) {
				const named = JSON.stringify(log.left[0].payload).match(/"[^"]*"/g)?.map(text => text.slice(1, -1)).filter(text => known.has(text)) ?? [];
				if (named.some(hash => !timeOf.has(hash))) break;
				const op = log.left.shift();
				log.last = Math.max(op.timestamp, log.last + 1, ...named.map(hash => timeOf.get(hash) + 1));
				timeOf.set(op.hash, log.last);
				moved = true;
			}
		}
	}
	return ops.filter(({ hash }) => timeOf.has(hash)).sort((a, b) => timeOf.get(a.hash) - timeOf.get(b.hash) || (a.hash < b.hash ? -1 : 1));
}

// With `sim.apart`, what others have written since that count has not arrived yet.
const hasArrived = ({ logId, hash }) => logId === who || sim().apart === undefined || !(Number(hash.slice(4)) > sim().apart);
const readable = topicId => opsOf(topicId).filter(hasArrived).filter(({ logId, position }) => reads(topicId) || position < (keptBy(topicId)?.[logId] ?? 0));

// The same bytes have the same one.
function hashOf(base64) {
	let hash = '';
	for (let seed = 1; seed <= 8; seed++) {
		let part = seed;
		for (let at = 0; at < base64.length; at++) part = Math.imul(part ^ base64.charCodeAt(at), 16777619);
		hash += (part >>> 0).toString(16).padStart(8, '0');
	}
	return hash;
}

const eventsOfAnother = ({ from, to }) => ({ events: [{ title: 'Canelons', day: new Date().toLocaleDateString('sv'), start: '14:00' }].filter(({ day }) => day >= from && day <= to) });

/** What runs of a query or a mutation need, and what it did. */
function contextOf(code, run) {
	const fail = (method, ...args) => {
		if (sim().fails?.(method, ...args)) throw new Error(`${method} failed`);
	};
	const ctx = folder => {
		const askOther = (method, name, input = {}, { tool } = {}) => {
			fail(method, name);
			const definition = code.external[`${folder}/${name}`];
			if (!definition) throw new Error(`there is no ${name}.json beside ${folder}`);
			if (readOnly) throw new Error('no other tool answers this');
			if (name === 'identity') {
				// The person decides, and all of it runs again.
				if (!shared.mayReadIdentity.has(who)) run.needs = allowsIdentity;
				if (!shared.mayReadIdentity.get(who)) throw new Error('no other tool answers this');
				return copy(identities()[who] ?? { name: '' });
			}
			(shared.called ??= []).push({ who, name, input: copy(input), tool });
			return copy(top.answers?.[name] ? top.answers[name](input) : definition.outputSchema.examples[0]);
		};
		const reading = {
			me: () => who,
			topic: (topicType, key = '') => `${topicType}/${key}`,
			listTopics: () => (run.reads.add('topics'), [...shared.members.keys()].filter(id => reads(id) || keptBy(id)).map(id => ({ kind: 'space', id, topicType: typeOf(id) }))),
			operationsInOrder: topicId => (run.reads.add(topicId), copy(inOrder(readable(topicId)))),
			allLogsForTopic: topicId => (run.reads.add(topicId), Object.entries(Object.groupBy(readable(topicId), ({ logId }) => logId)).map(([logId, log]) => ({ logId, author: logId, length: log.length }))),
			getLog: (topicId, logId, start, end) => (fail('getLog', topicId), run.reads.add(topicId), copy(readable(topicId).filter(op => op.logId === logId).slice(start, end))),
			getMembers: topicId => (run.reads.add(topicId), reads(topicId) ? copy(shared.members.get(topicId) ?? []) : []),
			readBlob: hash => {
				if (!shared.bytes?.has(hash)) throw new Error('that blob is not here yet');
				return shared.bytes.get(hash);
			},
			query: (name, input = {}) => {
				if (!code.queries[name]) throw new Error(`this tool has no queries/${name}/`);
				return copy(code.queries[name](copy(input), ctx(`queries/${name}`).reading) ?? null);
			},
			queryTool: (name, input, options) => askOther('queryTool', name, input, options),
			queryTools: (name, input) => {
				if (readOnly) return [];
				const output = askOther('queryTools', name, input);
				return [{ tool: { id: 'other', name: name === 'events' ? 'Menú setmanal' : 'Una altra eina' }, output: name === 'events' && !top.answers?.events ? eventsOfAnother(input) : output }];
			},
		};
		const writing = {
			...reading,
			mutateTool: (name, input, options) => askOther('mutateTool', name, input, options),
			createOperation: (topicId, type, payload, { blobs = [] } = {}) => {
				fail('createOperation', topicId, type, payload);
				if (run.grown.length === 1000) throw new Error('it may write 1000 operations at once');
				if (!reads(topicId)) throw new Error('not in this private topic');
				const get = hash => {
					const { author, type, payload, blobs, rules } = opsOf(topicId).find(other => other.hash === hash) ?? {};
					if (!author) throw new Error(`no operation ${hash}`);
					return copy({ author, type, payload, blobs, rules });
				};
				const op = copy({ author: who, type, payload, blobs, rules: 'rules' });
				if (code.rules[`${typeOf(topicId)}/${type}`](op, { get }) !== true) throw new Error(`the rules refuse ${type}`);
				const position = logOf(topicId, who).length;
				Object.assign(op, { hash: `hash${++shared.count}`, timestamp: now(), logId: who, position });
				opsOf(topicId).push(op);
				run.grown.push({ topicId, logId: who, author: who, length: position + 1 });
				return copy(op);
			},
			storeBlob: (file, { mime, topic } = {}) => {
				fail('storeBlob', mime, topic);
				const { base64, type } = typeof file === 'string' ? { base64: file, type: mime } : run.files[file.$file];
				const hash = hashOf(base64);
				(shared.bytes ??= new Map()).set(hash, base64);
				if (!shared.blobs.has(hash)) shared.blobs.set(hash, `data:${type};base64,${base64}`);
				return hash;
			},
			createSpace: topicType => {
				fail('createSpace', topicType);
				const topicId = `${topicType}/space${++shared.count}`;
				shared.members.set(topicId, [{ member: who, access: 'manage' }]);
				run.changedMembers.push(topicId);
				return topicId;
			},
			joinSpace: (_topicType, topicId) => topicId,
			myKeyBundle: () => `bundle-of-${who}`,
			addMember: (topicId, keyBundle, access = 'write') => {
				fail('addMember', topicId, keyBundle);
				const member = keyBundle.replace('bundle-of-', '');
				if (!mayManage(topicId)) throw new Error('only who manages it adds to it');
				if (shared.members.get(topicId).some(one => one.member === member)) throw new Error('already in it');
				shared.members.set(topicId, [...shared.members.get(topicId), { member, access }]);
				run.changedMembers.push(topicId);
				return member;
			},
			removeMember: (topicId, member) => {
				fail('removeMember', topicId, member);
				if (member !== who && !mayManage(topicId)) throw new Error('only who manages it removes others');
				if (!shared.members.get(topicId).some(one => one.member === member)) throw new Error('not in it');
				const lengths = {};
				for (const { logId } of opsOf(topicId)) lengths[logId] = (lengths[logId] ?? 0) + 1;
				shared.kept ??= new Map();
				shared.kept.set(topicId, { ...shared.kept.get(topicId), [member]: lengths });
				shared.members.set(topicId, shared.members.get(topicId).filter(one => one.member !== member));
				run.changedMembers.push(topicId);
			},
		};
		return { reading, writing };
	};
	return ctx;
}

/** Runs it again once the person decides, and leaves nothing of what fails. */
async function runCode(kind, name, input, files = []) {
	const code = await loadedCode();
	for (;;) {
		const run = { reads: new Set(), grown: [], changedMembers: [], files };
		const before = { lengths: new Map([...shared.ops].map(([id, ops]) => [id, ops.length])), members: new Map(shared.members), kept: new Map(shared.kept) };
		const folder = `${kind}/${name}`;
		if (!code[kind][name]) throw new Error(`this tool has no ${folder}/`);
		const ctx = contextOf(code, run)(folder)[kind === 'queries' ? 'reading' : 'writing'];
		let output, error;
		try {
			output = copy(code[kind][name](copy(input), ctx) ?? null);
		} catch (thrown) {
			error = thrown;
		}
		if (error || run.needs) {
			for (const [id, ops] of shared.ops) ops.length = before.lengths.get(id) ?? 0;
			shared.members.clear();
			before.members.forEach((members, id) => shared.members.set(id, members));
			shared.kept = before.kept;
		}
		if (run.needs) {
			shared.mayReadIdentity.set(who, await run.needs());
			continue;
		}
		if (error) throw error;
		for (const grown of run.grown) tellAll(shared.newOps, grown);
		for (const topicId of run.changedMembers) {
			tellAll(shared.memberChanges, { topicId });
			for (const { logId } of opsOf(topicId)) tellAll(shared.newOps, { topicId, logId, author: logId, length: logOf(topicId, logId).length });
		}
		return { output, reads: run.reads };
	}
}

export function query(name, input = {}, { onError = console.error } = {}) {
	const read = async () => (await wait(sim().delay ?? 0), runCode('queries', name, input));
	return {
		read,
		subscribe(onOutput) {
			let following = true, running = false, again = false, seen = null, last;
			const run = async () => {
				if (running) return void (again = true);
				running = true;
				do {
					again = false;
					try {
						const { output, reads } = await read();
						seen = reads;
						const asJson = JSON.stringify(output);
						if (following && asJson !== last) onOutput(output);
						last = asJson;
					} catch (error) {
						seen = null;
						if (following) onError(error);
					}
				} while (following && again);
				running = false;
			};
			const changed = ({ topicId }) => (running || !seen || seen.has(topicId) || seen.has('topics')) && run();
			const stops = [listen(shared.newOps, changed), listen(shared.memberChanges, changed)];
			run();
			return () => ((following = false), stops.forEach(stop => stop()));
		},
	};
}
export const get = async aQuery => (await aQuery.read()).output;

export async function mutate(name, input = {}) {
	if (readOnly) {
		offerApp();
		throw new Error('only looking');
	}
	const files = [];
	const withStandIns = value => {
		if (value instanceof ArrayBuffer || ArrayBuffer.isView(value)) value = new Blob([value]);
		if (value instanceof Blob) return { $file: files.push(value) - 1 };
		if (Array.isArray(value)) return value.map(withStandIns);
		if (value === null || typeof value !== 'object') return value;
		return Object.fromEntries(Object.entries(value).filter(([, field]) => field !== undefined).map(([name, field]) => [name, withStandIns(field)]));
	};
	const sent = withStandIns(input);
	const base64Of = async blob => ({ type: blob.type, base64: btoa(Array.from(new Uint8Array(await blob.arrayBuffer()), byte => String.fromCharCode(byte)).join('')) });
	const read = await Promise.all(files.map(base64Of));
	await wait(sim().delay ?? 0);
	return (await runCode('mutations', name, sent, read)).output;
}

/** The tool this one was cloned from, only for whoever cloned it: `top.author`. */
export const clonedFrom = async () => (top.author && top.author === who ? 'the-original' : null);

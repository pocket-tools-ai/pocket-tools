// A clone has what its original exports, and exports the same: `node test/bringing-in.mjs recipes`.
import assert from 'node:assert/strict'; import { globSync, readFileSync } from 'node:fs'; import path from 'node:path';
import { open } from './drive.mjs';
const chosen = process.argv.slice(2);
const exporting = globSync('*/mutations/bring-in').map(file => path.dirname(path.dirname(file))).filter(tool => chosen.length === 0 || chosen.includes(tool)).sort();

// What its scenarios write, as Marta and Joan, with a photo wherever one may go.
const fillFromScenarios = async ({ run }, tool) => {
	const written = {};
	for (const [topicType, steps] of Object.entries(JSON.parse(readFileSync(`${tool}/scenarios.json`)))) {
		if (topicType === 'profiles') continue;
		const isPrivate = JSON.parse(readFileSync(`${tool}/rules/topics/${topicType}/topic.json`)).private;
		const key = tool === 'documents' && topicType === 'document' ? written.acta : '';
		const topicId = isPrivate ? await run('marta', 'return w.eval("import(\'./__api.js\')").then(api => api.createSpace(a[0]))', topicType) : `${topicType}/${key}`;
		for (const { name, author, type, payload, refused } of steps) {
			if (refused) continue;
			const said = JSON.parse(JSON.stringify(payload), (_key, value) => (value?.$step ? (written[value.$step] ?? 'none') : value));
			const hash = await run(isPrivate || author !== 'joan' ? 'marta' : 'joan', `return w.eval("import('./__api.js')").then(async api => {
				const c = d.createElement("canvas"); c.width = c.height = 8; const blobs = a[1] === "add-recipe" ? [await api.storeBlob(c.toDataURL("image/jpeg").split(",")[1], "image/jpeg")] : [];
				await api.createOperation(a[0], a[1], a[2], { blobs }); return w.top.shared.ops.get(a[0]).at(-1).hash; }).catch(() => null)`, topicId, type, said);
			if (name && hash) written[name] = hash;
		}
	}
};

// What it exports, asked for until there is no `next`.
const exported = ({ run }, name) =>
	run('marta', `return w.eval("import('./__api.js')").then(async api => {
		const parts = []; for (let from = 0; from !== undefined; from = parts.at(-1).next) parts.push(await api.get(api.query(a[0], from ? { from } : {})));
		return parts; })`, name);
const together = parts => parts.flatMap(({ next, ...part }) => Object.values(part)[0]);
// The same text can be made of other updates.
const comparable = async ({ run }, tool, things) => {
	if (tool !== 'documents') return things;
	return Promise.all(things.map(async ({ title, updates }) => ({ title, text: await run('marta', 'return w.eval("import(\'./shared-text.js\')").then(m => m.textFromUpdates(a[0]))', updates) })));
};
const reload = async ({ run, b }, who) => { await run(who, 'w.location.reload()'); await b.pause(1300); };
const askedFor = ({ run }, name) => run('marta', 'return (w.top.shared.called ?? []).filter(c => c.name === a[0]).map(c => c.who)', name);
const operationCount = ({ b }) => b.execute(() => [...window.shared.ops].filter(([id]) => !id.startsWith('profiles/')).flatMap(([, ops]) => ops).length);

let failed = false;
for (const tool of exporting) {
	const t = await open(tool, 'ios');
	const { b, run, until, sim } = t;
	try {
		const name = path.basename(globSync(`${tool}/queries/export-*`)[0]);
		const asks = globSync(`${tool}/{queries,mutations}/*/external-queries/${name}.json`)[0], has = `${tool}/queries/${name}/definition.json`;
		assert.ok(asks, 'it calls what it exports');
		assert.equal(readFileSync(has, 'utf8'), readFileSync(asks, 'utf8'));
		await b.pause(800); await fillFromScenarios(t, tool);
		const parts = await exported(t, name), original = await comparable(t, tool, together(parts)); assert.ok(original.length > 0, 'there is something to export');

		// With something here, nothing is asked.
		await b.execute(() => (window.author = 'marta')); await reload(t, 'marta'); assert.deepEqual(await askedFor(t, name), []);

		// Empty, and only of who made it.
		await b.execute(parts => { const { ops, members } = window.shared; ops.clear(); members.clear(); window.parts = parts; window.partAt = {}; }, parts);
		await b.execute(name => { window.answers = { [name]: ({ from = 0 }) => { let at = 0; while (at < window.parts.length && from !== (at === 0 ? 0 : window.parts[at - 1].next)) at++; return window.parts[at]; } }; }, name);
		await reload(t, 'joan'); assert.deepEqual(await askedFor(t, name), [], 'who was invited is not asked');
		await b.execute(name => { window.kept = window.answers; window.answers = { [name]: () => { throw new Error('no other tool answers this'); } }; }, name);
		await reload(t, 'marta'); assert.equal(await operationCount(t), 0, 'the person said no'); assert.ok(!(await run('marta', 'return !!$(".dialog.modal-in, .toast.modal-in")')), 'and nothing is said');
		await b.execute(() => { window.answers = window.kept; window.shared.called = []; });
		await sim('{ fails: (m, name) => m === "queryTool" && name.startsWith("export-") }'); await reload(t, 'marta'); assert.equal(await operationCount(t), 0, 'the original could not answer'); assert.match(await run('marta', 'return $(".toast.modal-in")?.textContent ?? ""'), /No s’han pogut portar/); await sim('{}');

		await reload(t, 'marta'); await b.waitUntil(async () => (await operationCount(t)) > 0, { timeout: 8000, timeoutMsg: 'it is brought in' }); await until('marta', "!$('.dialog.modal-in')"); await b.pause(300);
		assert.deepEqual(await comparable(t, tool, together(await exported(t, name))), original); await t.shot('brought-in');
		assert.deepEqual(await askedFor(t, name), parts.map(() => 'marta'), 'each part once');
		await reload(t, 'marta'); assert.equal((await askedFor(t, name)).length, parts.length, 'and never again');
		assert.deepEqual(await t.errors(), []);
		console.log(tool, 'brings in', original.length, 'good');
	} catch (error) { failed = true; console.error(tool, 'bringing in:', error.message); await t.shot('failed'); }
	await t.close();
}
process.exit(failed ? 1 : 0);

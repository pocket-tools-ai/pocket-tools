import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('tasks', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op, allow, writeName } = t; const T = 'items/';
const rename = async (who, text) => { await type(who, '#item-name', text); await run(who, '$("#item-name").dispatchEvent(new w.Event("blur"))'); await b.pause(200); }; const nameOf = who => run(who, 'return $("#item-name").value'); const edits = () => run('marta', 'return w.top.shared.ops.get("items/").filter(o => o.type === "edit-item").length');
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty')");
	assert.ok(!(await run('marta', 'return $("#permission")')), 'only looking asks nothing');
	await click('marta', '#add-button'); assert.ok(await run('marta', 'return $("#item-save").classList.contains("disabled")'), 'nothing to save yet');
	const long = 'Comprar pomes vermelles, peres i una síndria ben grossa per al dinar de diumenge a casa els avis'; await type('marta', '#item-text', long); await t.shot('form');
	await run('marta', '$("#item-save").click(); $("#item-save").click()'); await allow('marta'); await until('joan', "all('#items li').length === 1"); await b.pause(600);
	assert.equal(await run('marta', 'return all("#items li").length'), 1, 'one, though tapped twice');
	const profile = who => run(who, 'return w.top.shared.ops.get("profiles/").filter(o => o.author === who).map(o => [o.payload.name, o.blobs.length])');
	assert.deepEqual(await profile('marta'), [['Marta Puig', 1]]); await until('joan', "$('#items').textContent.includes('Marta Puig')");
	const item = await run('marta', 'return w.top.shared.ops.get("items/").find(o => o.type === "add-item").hash');
	// A tick from a phone a year ahead can still be undone.
	await sim('{ clock: { joan: 365 * 864e5 } }'); await click('joan', '#items input[type=checkbox]'); await until('marta', "$('#items input').checked");
	await click('marta', '#items input[type=checkbox]'); await b.pause(300); assert.equal(await run('joan', 'return $("#items input").checked'), false); assert.equal(await run('marta', 'return $("#items input").checked'), false);
	// A clock set back does not lose the author's own newer edit.
	await op('marta', T, 'edit-item', { item, text: 'primer' }); await sim('{ clock: { marta: -864e5 } }'); await op('marta', T, 'edit-item', { item, text: long + '!' }); await until('joan', "$('#items').textContent.includes('avis!')"); await sim('{}');
	// The item's page: comments, and what the swipe does.
	await click('joan', '.open-item'); await type('joan', '#comment-text', 'I també <i>raïm</i>\nsense pinyol'); await run('joan', 'const e = $("#comment-text"); const press = shiftKey => e.dispatchEvent(new w.KeyboardEvent("keydown", { key: "Enter", shiftKey, bubbles: true, cancelable: true })); w.newLine = press(true); w.sent = !press(false); return 0'); await b.pause(450); assert.ok(await run('joan', 'return w.newLine && w.sent'), 'Enter sends, Shift makes a line'); await writeName('joan', 'Joan "Nano" <b>'); await until('marta', "$('#items .badge')?.textContent === '1'"); await t.shot('list');
	assert.ok(!(await run('joan', 'return $("#item-remove")')), 'only its author removes'); await click('marta', '.open-item'); await until('marta', "$('#comments .typed').textContent.includes('<i>raïm</i>')"); await until('marta', "$('#comments').textContent.includes('Joan \"Nano\" <b>') && $('#comments .avatar').textContent.trim() === 'J<'"); await b.pause(400); await t.shot('item');
	// Anyone renames it where they read it, whatever their clock says; Enter saves, once.
	assert.ok((await nameOf('marta')).endsWith('avis!')); await sim('{ clock: { joan: -9e8 } }'); const editsBefore = await edits(); await run('joan', '$("#item-name").focus()'); await type('joan', '#item-name', 'Pomes'); await run('joan', '$("#item-name").dispatchEvent(new w.KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); $("#item-name").dispatchEvent(new w.Event("blur"))'); await until('marta', "$('#item-name').value === 'Pomes'"); assert.equal(await edits(), editsBefore + 1); await sim('{}');
	// What is being typed stays when another name comes in, and nothing at all puts the name back.
	await type('marta', '#item-name', 'Pomes i pe'); await rename('joan', 'Peres'); assert.equal(await nameOf('marta'), 'Pomes i pe'); await rename('marta', 'Pomes i peres'); await until('joan', "$('#item-name').value === 'Pomes i peres'"); await rename('marta', '  '); assert.equal(await nameOf('marta'), 'Pomes i peres');
	// A write that fails keeps what was typed, and leaving the page saves it.
	await sim('{ fails: m => m === "createOperation" }'); await rename('marta', 'no va'); assert.equal(await nameOf('marta'), 'no va'); assert.equal(await nameOf('joan'), 'Pomes i peres'); await sim('{}'); await t.shot('rename'); await click('marta', '.page-current .back'); await until('joan', "$('#item-name').value === 'no va'"); await until('marta', "$('.page-current #items').textContent.includes('no va')");
	// Leaving a new one with something typed asks first.
	await b.pause(400); await click('marta', '#add-button'); await type('marta', '#item-text', 'altra cosa'); await click('marta', '#item-cancel'); await button('marta', 'Continua editant'); assert.ok(await run('marta', 'return !!$("#item-text")')); await click('marta', '#item-cancel'); await button('marta', 'Descarta'); await until('marta', "!$('#item-form')");
	await click('marta', '.open-item'); await b.pause(400); await click('marta', '.page-current #item-remove'); await button('marta', 'Esborra'); await until('marta', "$('.page-current #empty')", 'removed, back to the list');
	await until('joan', "$('#removed')");
	const deep = async (query, expr) => { await run('joan', 'w.location.href = "/tasks/?as=joan&theme=" + a[0] + a[1]', theme, query); await until('joan', expr); };
	await op('marta', T, 'add-item', { text: 'pa' }); assert.ok(await run('joan', 'return $("#comment-text") === null')); const pa = await run('marta', 'return w.top.shared.ops.get("items/").at(-1).hash');
	await sim('{ delay: 150 }'); await deep(`&route=/item/${pa}/`, "$('#item-name')?.value === 'pa'"); await deep(`&route=/item/${item}/`, "$('.page-current #removed')"); await sim('{}');
	await run('joan', 'w.location.href = "/tasks/?readOnly=1&theme=" + a[0]', theme); await until('joan', "w.location.search.includes('readOnly') && $('#items li')"); await click('joan', '#items input[type=checkbox]'); assert.equal(await run('joan', 'return $("#items input").checked'), false); assert.ok(await run('joan', 'return w.top.shared.offers > 0 && !$(".toast.modal-in")'));
	// What changes in the app is copied the next time it opens, once.
	const reopen = async who => { await run(who, 'w.location.href = "/tasks/?as=" + who + "&theme=" + a[0]', theme); await until(who, "$('#items')"); await b.pause(500); };
	await reopen('marta'); assert.equal((await profile('marta')).length, 1, 'the same is not written again'); await b.execute(() => (window.identities.marta = { name: 'Marta P.' })); await reopen('marta'); await reopen('marta'); assert.deepEqual(await profile('marta'), [['Marta Puig', 1], ['Marta P.', 0]]);
	await b.pause(400); await t.shot('end'); const errors = await t.errors(); assert.deepEqual(errors, []); console.log('tasks', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('tasks', theme, 'FAILED', e.message.slice(0, 400), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

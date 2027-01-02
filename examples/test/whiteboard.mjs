import assert from 'node:assert/strict'; import { readFileSync } from 'node:fs'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('whiteboard', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op, allow, shot } = t; const T = 'boards/';
const ops = kind => run('marta', 'return w.top.shared.ops.get("boards/").filter(o => o.type === a[0])', kind);
const count = async kind => (await ops(kind)).length;
const written = (kind, many) => b.waitUntil(async () => (await count(kind)) === many, { timeout: 5000, timeoutMsg: `${many} ${kind} written` });
// Real touches, from the middle of the person's screen. `strokes` are of one finger each, at once.
const touch = async (who, fingers, { pointerType = 'touch', pressure, lift = true, ms = 25 } = {}) => {
	const frame = await b.execute(id => { const box = document.getElementById(id).getBoundingClientRect(); return [Math.round(box.left + box.width / 2), Math.round(box.top + box.height / 2)]; }, who);
	const place = ([x, y]) => ({ x: Math.round(frame[0] + x), y: Math.round(frame[1] + y), origin: 'viewport', ...(pressure && { pressure }) });
	await b.performActions(fingers.map(({ path, wait = 0 }, i) => ({ type: 'pointer', id: `${pointerType}${i}`, parameters: { pointerType }, actions: [
		{ type: 'pause', duration: wait }, { type: 'pointerMove', duration: 0, ...place(path[0]) }, { type: 'pointerDown', button: 0, ...(pressure && { pressure }) },
		...path.slice(1).map(to => ({ type: 'pointerMove', duration: ms, ...place(to) })), ...(lift ? [{ type: 'pointerUp', button: 0 }] : []) ] })));
};
const line = (from, to, steps = 12) => Array.from({ length: steps + 1 }, (_, i) => [from[0] + (to[0] - from[0]) * i / steps, from[1] + (to[1] - from[1]) * i / steps]);
const wave = (y, wide = 120) => Array.from({ length: 30 }, (_, i) => [-wide + i * wide / 15, y + 30 * Math.sin(i / 4)]);
// How many points of a canvas have something on them.
const inked = (who, id = 'drawn') => run(who, 'const c = $("#" + a[0]); const p = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let n = 0; for (let i = 3; i < p.length; i += 4) if (p[i]) n++; return n', id);
const untilInked = (who, expected, id) => b.waitUntil(async () => expected(await inked(who, id)), { timeout: 5000, interval: 60, timeoutMsg: `${who} ${id ?? 'drawn'}: ${expected}` });
const some = n => n > 0, nothing = n => n === 0;
const reopen = async (who, query, expr) => { await run(who, 'w.location.href = "/whiteboard/?theme=" + a[0] + a[1]', theme, query); await until(who, expr); await b.pause(600); };
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty')"); await b.pause(500); await shot('empty');
	// A new board opens at once, one for two taps, and says it when it cannot.
	await sim('{ fails: m => m === "createOperation" }'); await click('marta', '#add-button'); await until('marta', "$('.toast.modal-in')"); await sim('{ delay: 100 }');
	await run('marta', '$("#add-button").click(); $("#add-button").click()'); await until('marta', "$('#blank')"); await b.pause(500); await sim('{}'); assert.equal(await count('add-board'), 1); await b.pause(2300); await shot('blank');
	const board = (await ops('add-board'))[0].hash; await click('joan', '.open-board'); await until('joan', "$('#blank')"); await b.pause(500);
	assert.ok(await run('marta', 'return $("#undo").classList.contains("disabled") && !$("#permission")'), 'nothing to undo, and only looking asks nothing');
	// The others see a stroke while it is drawn, and who draws it.
	await touch('marta', [{ path: wave(-60) }], { lift: false, ms: 30 }); await untilInked('joan', some, 'being-drawn'); assert.equal(await inked('joan'), 0, 'not an operation yet'); await until('joan', "$('#people-drawing .chip')"); assert.equal(await count('add-stroke'), 0);
	await b.pause(3300); assert.ok(await inked('joan', 'being-drawn') > 0, 'a finger that stays still is still there');
	await b.releaseActions(); await written('add-stroke', 1); await allow('marta'); await untilInked('joan', some); await untilInked('joan', nothing, 'being-drawn'); await untilInked('marta', some); assert.equal(await inked('marta', 'being-drawn'), 0);
	const [{ payload: first }] = await ops('add-stroke'); assert.ok(first.points.length > 5 && first.points.length < 30, `simplified: ${first.points.length}`); assert.ok(first.points.every(p => p.length === 2 && p.every(Number.isInteger)));
	// A tap is a dot, and a pen says how hard it presses.
	await touch('joan', [{ path: [[0, 60]] }]); await allow('joan'); await written('add-stroke', 2); assert.equal((await ops('add-stroke'))[1].payload.points.length, 1);
	await click('marta', '#choose-pen'); await b.pause(400); await shot('pen'); await click('marta', '[data-color=red]'); await b.pause(400); await click('marta', '#choose-pen'); await click('marta', '[data-width="160"]'); await b.pause(500);
	await touch('marta', [{ path: line([-100, 100], [100, 120]) }], { pointerType: 'pen', pressure: 0.8 }); await written('add-stroke', 3); const pen = (await ops('add-stroke'))[2].payload; assert.deepEqual([pen.color, pen.width, pen.points[0].length], ['red', 160, 3]);
	// Both at once, and a stroke of a phone a year ahead stays where it is.
	await sim('{ clock: { joan: 365 * 864e5 } }'); await touch('marta', [{ path: line([-120, 150], [0, 170]) }], { lift: false }); await op('joan', T, 'add-stroke', { board, color: 'green', width: 70, points: [[-1000, -1700], [900, -1600]] }); await b.releaseActions(); await written('add-stroke', 5); await sim('{}'); await b.pause(300);
	assert.equal(await inked('marta'), await inked('joan'), 'both see the same'); await b.pause(500); await shot('drawn');
	// Undo takes back one's own last things, as many as taps, and never another's.
	const mine = async () => (await ops('add-stroke')).filter(o => o.author === 'marta').map(o => o.hash);
	await sim('{ delay: 100 }'); await run('marta', '$("#undo").click(); $("#undo").click()'); await written('undo', 2); assert.deepEqual((await ops('undo')).map(o => o.payload.action).sort(), (await mine()).slice(-2).sort()); await sim('{}'); await b.pause(200);
	// The rubber takes whole strokes, anyone's, in one go that undo gives back.
	await click('marta', '#use-eraser'); await shot('eraser'); const before = await inked('marta'); await touch('marta', [{ path: line([-60, -190], [0, 80], 4) }]); await written('erase-strokes', 1); assert.equal((await ops('erase-strokes'))[0].payload.strokes.length, 3); await untilInked('joan', nothing); await untilInked('marta', nothing);
	await b.pause(200); assert.equal(await inked('joan', 'being-drawn'), 0, 'no message come late brings it back');
	await click('marta', '#undo'); await untilInked('joan', n => n === before); await untilInked('marta', n => n === before);
	// What cannot be written goes, and says so.
	await sim('{ fails: m => m === "createOperation" }'); await touch('marta', [{ path: line([-60, -190], [0, 80], 4) }]); await until('marta', "$('.toast.modal-in')"); await b.pause(400); await shot('failed-write'); await untilInked('marta', n => n === before);
	await click('marta', '#use-pen'); await touch('marta', [{ path: line([-100, 40], [100, 40]) }]); await b.pause(400); await untilInked('marta', n => n === before); assert.equal(await inked('marta', 'being-drawn'), 0); await sim('{}');
	// Two fingers move and zoom, and draw nothing even if one comes a little later. The one left moves it too.
	const strokes = await count('add-stroke'); await touch('marta', [{ path: line([-20, 0], [-90, 60]) }, { path: line([20, 0], [90, 60]), wait: 60 }]); await b.pause(300); assert.equal(await count('add-stroke'), strokes); assert.ok(await inked('marta') > before * 1.3, 'larger'); assert.equal(await inked('joan'), before, 'only for who does it'); await shot('zoomed');
	await click('marta', '#show-all'); await untilInked('marta', n => Math.abs(n - before) < before * 0.1);
	// Its name, what a menu has and who may.
	await click('joan', '#board-menu'); await shot('menu'); assert.deepEqual(await run('joan', 'return all(".actions-modal .actions-button, .popover-from-actions .item-link").map(e => e.querySelector(".actions-button-text, .item-title")?.textContent.trim() ?? e.textContent.trim())').then(texts => texts.filter(text => ['Canvia el nom', 'Buida', 'Esborra'].includes(text))), ['Canvia el nom', 'Buida']);
	const choose = async (who, text) => { await run(who, 'const e = all(".actions-button, .popover-from-actions .item-link").filter(e => e.textContent.includes(a[0])).at(-1); e.click()', text); await b.pause(700); };
	await choose('joan', 'Canvia el nom'); await type('joan', '.dialog input', 'El pla <b>nou</b>'); await shot('rename'); await sim('{ fails: m => m === "createOperation" }'); await button('joan', 'Desa'); await until('joan', "$('.dialog.modal-in input')?.value === 'El pla <b>nou</b>'"); await sim('{}'); await button('joan', 'Desa'); await until('marta', "$('#board-title').textContent === 'El pla <b>nou</b>'");
	await click('joan', '#board-menu'); assert.ok(!(await run('joan', 'return $(".actions-modal b:not(.actions-button b)") || all(".actions-label b, .popover-from-actions-label b").length')), 'a name is text in the menu'); await choose('joan', 'Canvia el nom'); await button('joan', 'Cancel·la');
	await run('marta', '$("#board-title").click()'); await b.pause(400); await type('marta', '.dialog input', 'Casa nostra'); await button('marta', 'Desa'); await until('joan', "$('#board-title').textContent === 'Casa nostra'");
	// Emptying asks, takes only what was there, and can be undone.
	await click('joan', '#board-menu'); await choose('joan', 'Buida'); await shot('clear'); assert.equal(await count('erase-strokes'), 1); await button('joan', 'Buida'); await untilInked('marta', nothing); await until('marta', "$('#blank')"); await click('joan', '#undo'); await untilInked('marta', some);
	// Leaving at once loses nothing, and says what could not be written.
	await click('marta', '[data-color=blue]'); const ofNow = await count('add-stroke'); await sim('{ delay: 700 }'); await touch('marta', [{ path: line([-100, 130], [100, 130]) }]); await click('marta', '.page-current .back'); await written('add-stroke', ofNow + 1); await sim('{}'); await until('marta', "$('.page-current #boards')"); await b.pause(500); await click('marta', '.page-current .open-board'); await untilInked('marta', some); await b.pause(500);
	// The boards, with what they have.
	const steps = JSON.parse(readFileSync(new URL('../whiteboard/scenarios.json', import.meta.url))).boards.filter(s => !s.refused && s.author); const hashes = {};
	const filled = value => value?.$step ? hashes[value.$step] : Array.isArray(value) ? value.map(filled) : value && typeof value === 'object' ? Object.fromEntries(Object.entries(value).map(([k, v]) => [k, filled(v)])) : value;
	for (const s of steps) { const hash = await op(s.author, T, s.type, filled(s.payload)); if (s.name) hashes[s.name] = hash; }
	await click('marta', '.page-current .back'); await until('marta', "all('.page-current .open-board').length === 4"); await b.pause(600); assert.ok(await run('marta', 'return all(".preview path").length > 10')); await shot('boards');
	await run('marta', 'all(".open-board").find(e => e.textContent.includes("avis")).click()'); await until('marta', "$('.page-current #board-title')?.textContent.includes('avis')"); await untilInked('marta', some); await b.pause(600); await shot('house');
	// Another board's strokes are not this one's; still when nothing changes.
	await run('marta', 'w.paints = 0; const clear = w.CanvasRenderingContext2D.prototype.clearRect; w.CanvasRenderingContext2D.prototype.clearRect = function (...x) { w.paints++; return clear.apply(this, x); }'); await b.pause(1200); assert.equal(await run('marta', 'return w.paints'), 0, 'still'); const house = await inked('marta'); await touch('joan', [{ path: line([-50, 0], [50, 0]) }]); await b.pause(300); assert.equal(await inked('marta'), house);
	assert.ok(await run('marta', 'const c = $("#drawn"); return c.width === Math.round(c.clientWidth * w.devicePixelRatio)'));
	// Removed meanwhile, even while someone draws on it.
	await touch('joan', [{ path: line([-50, 50], [50, 50]) }], { lift: false }); await op('marta', T, 'remove-board', { board }); await until('joan', "$('#removed')"); await b.releaseActions(); await b.pause(400); await shot('removed');
	await click('marta', '#board-menu'); await choose('marta', 'Esborra'); await button('marta', 'Esborra'); await until('marta', "$('.page-current #boards')");
	// A link opens its board, and without the app it only looks: a finger moves it.
	await sim('{ delay: 100 }'); await reopen('joan', `&as=joan&route=/board/${hashes.pla}/`, "$('.page-current #board-title')?.textContent === 'On posem els mobles'"); await untilInked('joan', some); await sim('{}');
	await reopen('joan', `&readOnly=1&route=/board/${hashes.pla}/`, "w.location.search.includes('readOnly') && $('#drawn')"); await untilInked('joan', some); assert.ok(await run('joan', 'return !$("#tools") && !$("#board-menu")')); const total = await count('add-stroke'); await touch('joan', [{ path: line([0, 0], [0, 60]) }]); await b.pause(200); assert.equal(await count('add-stroke'), total); assert.equal(await run('joan', 'return w.top.shared.offers'), 0); await shot('end');
	const errors = await t.errors(); assert.deepEqual(errors, []); console.log('whiteboard', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('whiteboard', theme, 'FAILED', e.message.slice(0, 500), e.stack?.split('\n').find(l => l.includes('whiteboard.mjs')), await t.errors()); await shot('failed'); process.exitCode = 1; } finally { await t.close(); }

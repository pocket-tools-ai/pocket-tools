import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('pong', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, allow, writeName } = t;
const status = who => run(who, 'return $(".page-current #status").textContent'); const points = () => b.execute(() => window.shared.ops.get('pair/joan-marta').filter(o => o.type === 'point').length);
const finger = (who, x, more = '') => run(who, `const c = $(".page-current #board"), r = c.getBoundingClientRect(); c.dispatchEvent(new w.PointerEvent("pointermove", { bubbles: true, isPrimary: true, clientX: r.left + r.width * a[0], clientY: r.top + 9 ${more} }))`, x);
const long = (f, why) => b.waitUntil(f, { timeout: 45000, interval: 60, timeoutMsg: why });
try {
	await until('marta', "$('#empty')"); await allow('marta'); await writeName('joan', 'Joan'); await until('marta', "$('#here')"); await b.pause(300); await t.shot('players'); const starts = () => b.execute(() => (window.shared.ops.get('pair/joan-marta') ?? []).filter(o => o.type === 'start').length);
	const ask = async (who, whom) => { await until(who, "$('.page-current #here .player-row')", 'says who is here'); await click(who, '#here .player-row'); await until(who, "$('.page-current #status')?.textContent.startsWith('Esperant')"); await until(whom, "$('.dialog.modal-in .dialog-title')?.textContent.includes('vol jugar')"); };
	await ask('marta', 'joan'); await t.shot('asked');
	// No is told, once; and who stops waiting takes the request away.
	await button('joan', 'Ara no'); await until('marta', "$('.page-current #status').textContent === 'Joan ara no pot jugar'"); await b.pause(1200); assert.ok(!(await run('joan', 'return $(".dialog.modal-in")'))); await click('marta', '#stop-asking'); await b.pause(4000);
	await ask('marta', 'joan'); await click('marta', '#stop-asking'); await until('joan', "!$('.dialog.modal-in')", 'the request goes'); assert.equal(await starts(), 0);
	await ask('marta', 'joan'); await button('joan', 'Juga'); for (const who of ['marta', 'joan']) await until(who, "$('.page-current #countdown')", 'counts down'); await t.shot('countdown'); assert.equal(await starts(), 1); assert.equal(await points(), 0); for (const who of ['marta', 'joan']) await until(who, "!$('.page-current #countdown')", 'begins');
	for (const who of ['marta', 'joan']) await until(who, "$('.page-current #status').textContent === '0 – 0'", 'both live'); await finger('joan', 0); await b.pause(200); await t.shot('live');
	// The first point fails to be kept once, and is tried again.
	await b.execute(() => { let failed = 0; window.sim = { fails: (m, _t, type) => m === 'createOperation' && type === 'point' && failed++ < 1 }; });
	await long(async () => (await points()) >= 1, 'a point'); await sim('{}'); await b.pause(300);
	// Leaving and asking again goes on where it was, and the ball waits meanwhile.
	const kept = await points(); await click('marta', '.page-current .back'); await b.pause(900); const during = await points(); await until('joan', "$('.page-current #status').textContent.includes('Esperant')"); await b.pause(900); assert.equal(await points(), during, 'nobody scores alone'); assert.ok(during - kept <= 1); assert.ok((await run('marta', 'return $("#here").textContent')).includes('Partida a mitges'));
	await click('marta', '#here .player-row'); await until('marta', "$('.page-current #board')", 'who is still there needs no question'); const total = (await status('marta')).match(/\d/g).reduce((a, c) => a + Number(c), 0); assert.ok(total >= kept, 'the score stays'); assert.equal(await starts(), 1);
	await long(async () => (await status('joan')).includes('guanyat'), 'ends'); await b.pause(200); const [m, j] = [await status('marta'), await status('joan')]; assert.ok([m, j].some(s => s.startsWith('Has guanyat!')) && [m, j].some(s => s.startsWith('Ha guanyat')), m + ' | ' + j); await t.shot('ended'); const n = await points(); await b.pause(500); assert.equal(await points(), n, 'no point after the end');
	assert.equal(await run('marta', 'return all(".page-current .player-won").map(e => e.textContent).join("")'), m.startsWith('Has') ? '10' : '01'); await click('joan', '.page-current #again'); await until('marta', "$('.dialog.modal-in')"); await button('marta', 'Juga'); for (const who of ['marta', 'joan']) await until(who, "$('.page-current #countdown')", 'again'); assert.equal(await starts(), 2);
	// Whoever closes it is no longer here.
	await run('joan', 'w.location.href = "about:blank"'); await click('marta', '.page-current .back'); await b.waitUntil(() => run('marta', 'return $("#away .player-row") && !$("#here")'), { timeout: 16000, timeoutMsg: 'gone' });
	assert.deepEqual(await t.errors(), []); console.log('pong', theme, dark ?? 'light', 'all good:', m, '|', j);
} catch (e) { console.log('pong', theme, 'FAILED', e.message.slice(0, 500), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

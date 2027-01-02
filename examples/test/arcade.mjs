import assert from 'node:assert/strict'; import { newGame, jump, step, STEP_SECONDS } from '../arcade/ui/flock.js'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('arcade', theme, { dark: !!dark }); const { b, run, until, click, button, sim, op, allow } = t; const T = 'scores/';
// ---- The rules of the game, without a screen ----
const seconds = (game, howMany) => { for (let steps = Math.round(howMany / STEP_SECONDS); steps > 0; steps--) { const event = step(game); if (event) return event; } return null; };
const jumpAt = (game, angle) => { const { flea } = game; Object.assign(flea, { angle, x: flea.sheep.x + Math.cos(angle) * flea.sheep.radius, y: flea.sheep.y + Math.sin(angle) * flea.sheep.radius }); assert.ok(jump(game)); assert.ok(!jump(game), 'not twice in the air'); return seconds(game, 2); };
const towards = ({ flea: { sheep }, sheep: all }, off = 0) => { const next = all.find(({ number }) => number === sheep.number + 1); return Math.atan2(next.y - sheep.y, next.x - sheep.x) + off; };
{
	const game = newGame(); assert.equal(seconds(game, 60), null, 'the first never wakes');
	const landed = jumpAt(game, towards(game)); assert.deepEqual([landed.type, landed.isCentred, landed.gained, game.points], ['landed', true, 2, 2]);
	const again = jumpAt(game, towards(game)); assert.equal(again.gained, 3, 'more in a row'); const edge = jumpAt(game, towards(game, 0.16)); assert.deepEqual([edge.isCentred, edge.gained], [false, 1]);
	assert.equal(seconds(game, 30).type, 'woke'); assert.ok(game.isOver && !jump(game)); assert.equal(seconds(game, 5), null, 'it ends once');
	const missed = newGame(); assert.equal(jumpAt(missed, Math.PI / 2).type, 'missed'); assert.ok(missed.isOver);
	// It can always go on: far on, each next one can still be reached.
	for (let round = 0; round < 20; round++) { const long = newGame(); for (let number = 0; number < 150; number++) assert.equal(jumpAt(long, towards(long)).type, 'landed', `reaches ${number}`); assert.ok(long.sheep.length < 10, 'those left behind are forgotten'); }
}
// ---- On the screen ----
// Plays by what it sees drawn: taps when the flea is between its sheep and the next one.
const pilot = who => run(who, `
	const pen = w.CanvasRenderingContext2D.prototype, { translate, rotate, setTransform } = pen; let drawn = [];
	pen.setTransform = function (...all) { drawn = []; return setTransform.apply(this, all); };
	pen.translate = function (x, y) { drawn.push({ x, y }); return translate.call(this, x, y); };
	pen.rotate = function (angle) { rotate.call(this, angle); if (!w.plays || $('#result')) return;
		const flea = drawn.at(-1), sheep = drawn.slice(1, -1), on = sheep.reduce((a, c) => Math.hypot(c.x - flea.x, c.y - flea.y) < Math.hypot(a.x - flea.x, a.y - flea.y) ? c : a), next = sheep[sheep.indexOf(on) + 1];
		if (Math.hypot(on.x - flea.x, on.y - flea.y) > 70) return; const off = Math.atan2(next.y - on.y, next.x - on.x) - Math.atan2(flea.y - on.y, flea.x - on.x);
		if (Math.cos(off) > 0.997) w.tap(); };
	w.tap = () => { for (const type of ['pointerdown', 'pointerup']) $('#scene')?.dispatchEvent(new w.PointerEvent(type, { bubbles: true, isPrimary: true })); };`);
const points = who => run(who, 'return Number($("#points")?.textContent)'); const mine = who => run(who, 'return (w.top.shared.ops.get("scores/") ?? []).filter(o => o.author === who).map(o => o.payload.points)');
const reach = async (who, atLeast) => { await run(who, 'w.plays = true'); await b.waitUntil(async () => (await points(who)) >= atLeast, { timeout: 40000, interval: 40, timeoutMsg: `${who} reaches ${atLeast}` }); await run(who, 'w.plays = false'); };
const fall = async who => { await b.waitUntil(async () => { await run(who, 'if (!$("#result")) w.tap()'); return run(who, 'return !!$("#result")'); }, { timeout: 60000, interval: 170, timeoutMsg: 'the game ends' }); await b.pause(200); return run(who, 'return { points: Number($("#result .points").textContent), verdict: $("#result .verdict").textContent }'); };
const play = async who => { await click(who, '.page-current #play'); await until(who, "$('.page-current #scene')"); await b.pause(500); };
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty') && $('#how-it-goes')"); await pilot('marta'); await pilot('joan'); await b.pause(400); await t.shot('empty');
	assert.ok(!(await run('marta', 'return $("#permission")')), 'only looking asks nothing');
	// Nothing goes on until the first jump; then points, and hidden it waits.
	await play('marta'); await play('joan'); await b.pause(1500); assert.equal(await points('marta'), 0); await until('marta', "$('#how-to')"); await t.shot('ready');
	await reach('marta', 12); await t.shot('playing'); const hide = hidden => run('marta', 'Object.defineProperty(d, "hidden", { configurable: true, value: a[0] }); d.dispatchEvent(new w.Event("visibilitychange"))', hidden);
	await hide(true); await until('marta', "$('#paused')"); const before = await points('marta'); await hide(false); await b.pause(6000); assert.equal(await points('marta'), before); assert.ok(await run('marta', 'return !!$("#paused") && !$("#result")'), 'still there after a while'); await t.shot('paused');
	await run('marta', 'w.tap()'); await until('marta', "!$('#paused')"); await reach('marta', before + 6); await b.pause(3800); await t.shot('waking');
	const first = await fall('marta'); assert.equal(first.verdict, 'Rècord nou!'); await until('marta', "$('#permission')", 'asks who it is before others see it'); await allow('marta'); await b.waitUntil(async () => (await mine('marta')).length === 1); assert.deepEqual(await mine('marta'), [first.points]); await t.shot('record');
	// Less than that is not published. Twice on the button is one game.
	await run('marta', '$("#again").click(); $("#again")?.click()'); await until('marta', "$('#points')?.textContent === '0'"); await reach('marta', 1); const second = await fall('marta'); assert.ok(second.points < first.points, 'a short one'); assert.equal(second.verdict, `El teu rècord és ${first.points}.`); assert.equal((await mine('marta')).length, 1);
	// Joan's cannot be saved, and he tries again; two taps save it once.
	await sim('{ fails: m => m === "createOperation" }'); await reach('joan', 5); const joans = await fall('joan'); await click('joan', '#permission #deny'); await until('joan', "$('.dialog input')"); await b.pause(400); await button('joan', 'Cancel·la'); await until('joan', "$('#save-again')"); await b.pause(500); await t.shot('not-saved'); await sim('{ delay: 100 }'); await run('joan', 'const e = $("#save-again"); e.click(); e.click()'); await b.pause(500); assert.deepEqual(await mine('joan'), [joans.points]); assert.ok(await run('joan', 'return !$("#save-again")')); await sim('{}');
	// One not saved goes with the next game.
	await sim('{ fails: m => m === "createOperation" }'); await click('joan', '#again'); await reach('joan', joans.points + 4); const better = await fall('joan'); await until('joan', "$('#save-again')"); await sim('{}'); await click('joan', '#again'); await fall('joan'); await b.pause(200); assert.deepEqual(await mine('joan'), [joans.points, better.points]);
	// Leaving halfway keeps what there was.
	await click('joan', '#again'); await reach('joan', better.points + 3); const left = await points('joan'); await click('joan', '#close'); await until('joan', "$('.page-current #ranking')"); await b.pause(500); assert.ok((await mine('joan')).at(-1) >= left); assert.equal((await mine('joan')).length, 3);
	await click('marta', '#leave'); await until('marta', "$('.page-current #record')"); assert.equal(await run('marta', 'return Number($("#record").textContent)'), first.points);
	// Who has it, all time and this week: a clock a year off is only out of the week, and the first of two alike goes first.
	const rows = who => run(who, 'return all("#ranking li").map(e => [e.querySelector(".item-title").textContent.trim(), Number(e.querySelector(".item-after").textContent)])'); await sim('{ clock: { joan: -365 * 864e5 } }'); await op('joan', T, 'add-score', { points: 9999 }); await sim('{}');
	await until('marta', "$('#ranking').textContent.includes('9999')"); assert.deepEqual((await rows('marta')).map(([name]) => name), ['Algú', 'Tu']); await click('marta', '#this-week'); assert.ok(!(await rows('marta')).some(([, points]) => points === 9999)); await b.pause(300); await t.shot('home');
	await op('marta', T, 'add-score', { points: 9999 }); await click('marta', '#all-time'); await until('marta', "all('#ranking li').length === 2"); assert.deepEqual((await rows('marta')).map(([name]) => name), ['Algú', 'Tu'], 'the first to have it'); assert.deepEqual((await rows('joan'))[1], ['Marta Puig', 9999]);
	// Less than his of last year, and still his best of this week.
	const ofThisWeek = Math.max(...(await mine('joan')).filter(points => points < 9999)); await play('joan'); await reach('joan', ofThisWeek + 1); const weekly = await fall('joan'); assert.equal(weekly.verdict, 'La teva millor d’aquesta setmana!'); assert.equal((await mine('joan')).at(-1), weekly.points); await click('joan', '#leave');
	// The sound can be turned off, and stays so until it closes.
	await play('marta'); await click('marta', '#sound'); assert.equal(await run('marta', 'return $("#sound").getAttribute("aria-label")'), 'Posa el so'); await click('marta', '#close'); await until('marta', "$('.page-current #play')"); await b.pause(500); await play('marta'); assert.equal(await run('marta', 'return $("#sound").getAttribute("aria-label")'), 'Posa el so');
	// A real finger, since only that lets a page sound: she jumps with a note, and with none when it is off.
	await run('marta', 'const Note = w.OscillatorNode; w.notes = 0; w.OscillatorNode = class extends Note { constructor(...all) { super(...all); w.notes++; } }'); const touch = async () => { const { x, y } = await b.execute(() => { const box = document.getElementById('marta').getBoundingClientRect(); return { x: Math.round(box.x + box.width / 2), y: Math.round(box.y + box.height / 2) }; }); await b.action('pointer', { parameters: { pointerType: 'touch' } }).move({ x, y }).down().up().perform(); }; const notes = () => run('marta', 'return w.notes');
	await touch(); await until('marta', "$('#result')"); assert.equal(await notes(), 0, 'silent'); await click('marta', '#sound'); await click('marta', '#again'); await touch(); await until('marta', "w.notes > 0", 'it sounds'); await until('marta', "$('#result')"); assert.ok((await notes()) >= 2, 'the jump and how it ended');
	// Only looking, it can be played and nothing is written.
	const offers = await b.execute(() => window.shared.offers); await run('joan', 'w.location.href = "/arcade/?readOnly=1&theme=" + a[0]', theme); await until('joan', "w.location.search.includes('readOnly') && $('#ranking')"); await pilot('joan'); await b.pause(300); await t.shot('read-only'); await run('joan', 'w.Math.random = () => 0.12'); await play('joan'); await reach('joan', 21); await t.shot('black'); assert.equal((await fall('joan')).verdict, ''); assert.equal(await b.execute(() => window.shared.offers), offers, 'nobody is bothered');
	await b.pause(300); await t.shot('end'); assert.deepEqual(await t.errors(), []); console.log('arcade', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('arcade', theme, 'FAILED', e.stack.slice(0, 700), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

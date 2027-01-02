import assert from 'node:assert/strict'; import { open } from './drive.mjs'; import { cellsOfShips } from '../battleship/ui/fleet.js';
const [theme, dark] = process.argv.slice(2); const t = await open('battleship', theme, { dark: !!dark }); const { b, run, until, click, button, sim, op, allow, writeName } = t;
const P = 'pair/joan-marta'; const otherOf = who => (who === 'marta' ? 'joan' : 'marta');
const opsOf = type => b.execute((P, type) => (window.shared.ops.get(P) ?? []).filter(o => o.type === type), P, type);
const status = who => run(who, 'return $(".page-current #status").textContent.trim()'); const more = who => run(who, 'return $(".page-current #status-more").textContent.trim()');
const statusIs = (who, text) => until(who, `$('.page-current #status')?.textContent.trim() === ${JSON.stringify(text)}`);
const fleetOf = async who => cellsOfShips(await b.execute(who => [...window.shared.ops].filter(([id, ops]) => id.startsWith('fleets/') && ops[0]?.author === who).flatMap(([, ops]) => ops).at(-1).payload.ships, who));
const cell = (sea, at) => `.page-current ${sea} [data-cell="${at}"]`;
const shoot = async (who, at) => { await click(who, cell('#their-sea', at)); await run(who, '$(".page-current #shoot").click()'); await b.pause(250); };
const mark = (who, sea, at) => run(who, 'return $(a[0]).querySelector(".mark")?.classList[1] ?? null', cell(sea, at));
const placed = who => run(who, 'return all(".page-current #my-ships .ship").map(e => e.style.gridArea)');
// A finger on the ship at `at`, moved by so many cells, as pointer events.
const finger = (who, ship, columns, rows, end = 'pointerup') => run(who, 'const e = all(".page-current #my-ships .ship")[a[0]].getBoundingClientRect(), board = $(".page-current .placing"), side = $(".page-current #my-ships").getBoundingClientRect().width / 8; board.setPointerCapture = () => {}; const x = e.left + side / 2 - 3, y = e.top + side / 2 - 3; const send = (type, k) => board.dispatchEvent(new w.PointerEvent(type, { bubbles: true, pointerId: 1, clientX: x + k * a[1] * side, clientY: y + k * a[2] * side })); send("pointerdown", 0); if (a[1] || a[2]) { send("pointermove", .5); send("pointermove", 1); } if (a[3]) send(a[3], 1);', ship, columns, rows, end).then(() => b.pause(150));
const reopen = async who => { await run(who, 'w.location.href = "/battleship/?as=" + who + "&theme=" + a[0]', theme); await until(who, "$('.match')"); await b.pause(500); };
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty')"); await allow('marta'); await writeName('joan', 'Joan <b>'); await t.shot('empty');
	await click('marta', '#new-match'); await until('marta', "$('.popup .person')"); await b.pause(400); await t.shot('choose'); await click('marta', '.popup .person'); await until('marta', "$('.page-current #my-ships')"); await b.pause(600);

	// Placing: shuffled, dragged, turned with a tap, and always where it fits.
	assert.equal((await placed('marta')).length, 4); await t.shot('placing');
	const area = async (who, ship) => (await placed(who))[ship].split('/').map(Number); const isVertical = ([top, , bottom]) => bottom - top > 1;
	const before = await area('marta', 3); await finger('marta', 3, 0, 0); assert.notEqual(isVertical(await area('marta', 3)), isVertical(before), 'a tap turns it');
	const unmoved = await placed('marta'); await finger('marta', 1, 3, 3, 'pointercancel'); assert.deepEqual(await placed('marta'), unmoved, 'a finger taken away puts it back');
	// Where there is less room the sea is narrower than its place, and the ship still follows the finger.
	const narrow = height => run('marta', '$(".page-current .placing").style.maxHeight = a[0]', height); await narrow('200px'); const [top, left] = await area('marta', 3); const [rows, columns] = [top > 4 ? -3 : 3, left > 4 ? -3 : 3]; await finger('marta', 3, columns, rows, null); assert.deepEqual((await area('marta', 3)).slice(0, 2), [top + rows, left + columns]); await finger('marta', 3, 0, 0, 'pointercancel'); await narrow('');
	await finger('marta', 3, 9, 9, null); assert.ok(await run('marta', 'return $(".page-current .ship-held")')); await t.shot('dragging'); await finger('marta', 3, 0, 0);
	for (let i = 0; i < 12; i++) await finger('marta', i % 4, (i % 3) * 3 - 3, i % 5 - 2);
	await run('marta', '$(".page-current #shuffle").click()'); await b.pause(100);

	// A write that fails leaves the ships as they were, and a double tap starts one match.
	const chosen = await placed('marta'); await sim('{ fails: (m, topic, type) => m === "createOperation" && type === "start" }'); await click('marta', '.page-current #ready'); assert.deepEqual(await placed('marta'), chosen); assert.equal((await opsOf('start')).length, 0); await sim('{ delay: 80 }');
	await run('marta', '$(".page-current #ready").click(); $(".page-current #ready").click()'); await statusIs('marta', 'Esperant Joan <b>'); await sim('{}'); assert.equal((await opsOf('start')).length, 1);
	assert.ok(!JSON.stringify(await opsOf('start')).includes('ships'), 'where they are is not told'); await until('joan', "$('#requests .match')"); await t.shot('request');

	// Whoever joins shoots first.
	await click('joan', '#requests .match'); await statusIs('joan', 'Marta Puig vol jugar'); await b.pause(500); await t.shot('joining'); await click('joan', '.page-current #ready'); await statusIs('joan', 'Et toca: tria on dispares'); assert.equal((await opsOf('join')).length, 1);
	const [martas, joans] = [await fleetOf('marta'), await fleetOf('joan')]; const waterOf = fleet => Array.from({ length: 64 }, (_, at) => at).filter(at => !fleet.flat().includes(at)); const [martasWater, joansWater] = [waterOf(martas), waterOf(joans)];
	await click('marta', cell('#their-sea', 3)); assert.equal(await mark('marta', '#their-sea', 3), null, 'not her turn'); assert.ok(await run('joan', 'return $(".page-current #shoot").classList.contains("disabled")'));
	await click('joan', cell('#their-sea', martasWater[0])); await click('joan', cell('#their-sea', martas[3][0])); assert.equal(await mark('joan', '#their-sea', martasWater[0]), null, 'aiming elsewhere'); assert.equal(await mark('joan', '#their-sea', martas[3][0]), 'mark-aim'); await t.shot('aiming');
	await sim('{ fails: m => m === "createOperation" }'); await run('joan', '$(".page-current #shoot").click()'); await b.pause(200); assert.equal(await mark('joan', '#their-sea', martas[3][0]), 'mark-aim', 'still aiming'); await sim('{ delay: 50 }');
	await run('joan', '$(".page-current #shoot").click(); $(".page-current #shoot").click()'); await until('joan', `$('${cell('#their-sea', martas[3][0])} .mark-hit')`); await sim('{}'); assert.equal((await opsOf('shoot')).length, 1, 'one shot, though tapped twice'); assert.equal((await opsOf('answer')).length, 1, 'answered by itself');
	await statusIs('marta', 'Et toca: tria on dispares'); assert.equal(await more('marta'), 'El seu: tocat'); assert.equal(await mark('marta', '#my-sea', martas[3][0]), 'mark-hit');

	// An answer that cannot be written is tried again, and the match waits meanwhile.
	await sim('{ fails: (m, topic, type) => m === "createOperation" && type === "answer" }'); await shoot('marta', joansWater[0]); await statusIs('marta', 'Esperant Joan <b>'); assert.equal(await mark('marta', '#their-sea', joansWater[0]), 'mark-waiting'); await b.pause(300); await t.shot('waiting'); await sim('{}'); await until('marta', `$('${cell('#their-sea', joansWater[0])} .mark-water')`);
	// Shot at once is not shot again, and a clock a year behind changes nothing.
	await sim('{ clock: { joan: -365 * 864e5 } }'); await click('joan', cell('#their-sea', martas[3][0])); assert.equal(await mark('joan', '#their-sea', martas[3][0]), 'mark-hit'); await shoot('joan', martas[3][1]); await until('joan', `$('${cell('#their-sea', martas[3][1])} .mark-sunk')`); assert.ok(await run('joan', 'return all(".page-current .ship-left-sunk").length === 1 && !!$(".page-current #their-sea .ship-sunk")')); await sim('{}');
	// Taking it back is late, and somebody else in their topic is left out.
	const marked = () => run('joan', 'return all(".page-current #their-sea .mark").length'); const markedBefore = await marked(); const [first] = await opsOf('shoot'); await op('joan', P, 'shoot', { after: first.payload.after, cell: 63 }); await b.pause(200); assert.equal(await marked(), markedBefore); assert.equal(await mark('joan', '#their-sea', martas[3][0]), 'mark-sunk');
	await b.execute(P => { const ops = window.shared.ops.get(P); ops.push({ hash: 'latepau', author: 'pau', logId: 'pau', position: 0, timestamp: 1, type: 'start', payload: { fleet: 'f'.repeat(64) }, blobs: [], rules: 'rules' }); window.shared.newOps.forEach(l => l({ topicId: P, logId: 'pau', author: 'pau', length: 1 })); }, P); await b.pause(200); await statusIs('marta', 'Et toca: tria on dispares');
	// Opened again, the ships are still there, and a shot received meanwhile is answered on opening.
	await run('joan', 'w.location.href = "about:blank"'); await b.pause(300); await shoot('marta', joans[0][0]); await statusIs('marta', 'Esperant Joan <b>'); await reopen('joan'); await until('marta', `$('${cell('#their-sea', joans[0][0])} .mark-hit')`); await click('joan', '#my-turn .match'); await until('joan', "$('.page-current #my-sea .ship')"); assert.equal(await run('joan', 'return all(".page-current #my-sea .ship").length'), 4);

	// To the end: Marta wins, and both are checked.
	const joanShoots = martasWater.slice(1), martaShoots = [...joansWater.slice(1, 4), ...joans.flat().slice(1)];
	for (const [turn, at] of martaShoots.entries()) {
		await shoot('joan', joanShoots[turn]); await statusIs('marta', 'Et toca: tria on dispares'); await shoot('marta', at);
		if (turn < martaShoots.length - 1) await statusIs('joan', 'Et toca: tria on dispares');
		if (turn === 9) { await b.pause(400); await t.shot('halfway'); }
	}
	await statusIs('marta', 'Has guanyat'); await statusIs('joan', 'Ha guanyat Marta Puig'); await until('marta', "$('.page-current #status-more').textContent === 'Comprovat: ningú ha fet trampes.'"); assert.equal((await opsOf('reveal')).length, 2); assert.equal(await run('joan', 'return all(".page-current #their-sea .ship").length'), 4, 'he sees where hers were');
	assert.deepEqual(await run('joan', 'return all(".page-current .player-won").map(e => e.textContent)'), ['0', '1']); await b.pause(500); await t.shot('ended');

	// Playing again: whoever had not seen the end is told it. Both at once is one match, with the ships each placed.
	await click('joan', '.page-current #again'); await click('marta', '.page-current #again'); await statusIs('marta', 'Posa els teus vaixells'); await b.pause(300);
	await sim('{ apart: window.shared.count }'); await Promise.all(['joan', 'marta'].map(who => run(who, '$(".page-current #ready").click()'))); await b.pause(600); await sim('{}'); await b.execute(P => window.shared.newOps.forEach(hear => hear({ topicId: P, logId: 'marta', author: 'marta', length: 0 })), P); await b.pause(2500); assert.equal((await opsOf('start')).filter(o => o.author !== 'pau').length, 3); assert.equal((await opsOf('join')).length, 2, 'joined by itself');
	const secondStarts = (await opsOf('start')).slice(-2); const join = (await opsOf('join')).at(-1); const [shooter, liar] = [join.author, otherOf(join.author)]; await statusIs(shooter, 'Et toca: tria on dispares'); assert.ok(secondStarts.some(o => o.payload.fleet === join.payload.fleet));

	// A cheat: whoever is shot at says "water" to a hit, once, before their device answers. Everyone sees it at the end.
	const [liars, shooters] = [await fleetOf(liar), await fleetOf(shooter)]; const shootersWater = waterOf(shooters);
	await run(liar, 'w.location.href = "about:blank"'); await b.pause(300); await shoot(shooter, liars[0][0]); await b.execute((P, liar) => { const ops = window.shared.ops.get(P); const shot = ops.findLast(o => o.type === 'shoot'); const position = ops.filter(o => o.logId === liar).length; ops.push({ hash: 'lie', author: liar, logId: liar, position, timestamp: Date.now() * 1000, type: 'answer', payload: { after: shot.hash, result: 'water' }, blobs: [], rules: 'rules' }); window.shared.newOps.forEach(l => l({ topicId: P, logId: liar, author: liar, length: position + 1 })); }, P, liar); await until(shooter, `$('${cell('#their-sea', liars[0][0])} .mark-water')`);
	await reopen(liar); await click(liar, '#my-turn .match'); await until(liar, "$('.page-current #their-sea')"); await b.pause(400);
	const liarShoots = shooters.flat(), otherShoots = shootersWater; const missed = waterOf(liars);
	for (const [turn, at] of liarShoots.entries()) { await shoot(liar, at); if (turn < liarShoots.length - 1) { await statusIs(shooter, 'Et toca: tria on dispares'); await shoot(shooter, missed[turn]); await statusIs(liar, 'Et toca: tria on dispares'); } }
	await statusIs(shooter, 'Has guanyat'); assert.match(await more(shooter), /^Trampes: els seus/); assert.match(await more(liar), /^Trampes: els teus/); await b.pause(400); await t.shot('cheated');

	// The first screen says how each stands. Whoever has not seen the end finds it when asked to play again.
	await click(shooter, '.page-current .back'); await b.pause(400); await t.shot('matches'); await click(liar, '.page-current #again'); await b.pause(400); await click(liar, '.page-current #ready'); await click(shooter, '#requests .match'); await until(shooter, "$('.page-current #status-more')?.textContent.startsWith('Has guanyat l’última partida.')"); await b.pause(500); await t.shot('again');
	// Without the ships, it says so instead of making an answer up.
	await click(shooter, '.page-current #ready'); await statusIs(shooter, 'Et toca: tria on dispares'); await b.execute(liar => { for (const [id, ops] of window.shared.ops) if (id.startsWith('fleets/') && ops[0]?.author === liar) window.shared.ops.set(id, []); }, liar); await reopen(liar); await shoot(shooter, 0); await click(liar, '#my-turn .match'); await statusIs(liar, 'Falten els teus vaixells'); await b.pause(500); await t.shot('ships-missing');

	await run('joan', 'w.location.href = "/battleship/?readOnly=1&theme=" + a[0]', theme); await until('joan', "w.location.search.includes('readOnly') && $('#empty')"); assert.ok(!(await run('joan', 'return $("#permission")'))); await t.addingOffersTheApp('joan', '#new-match'); await t.shot('read-only');
	assert.deepEqual(await t.errors(), []); console.log('battleship', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('battleship', theme, 'FAILED', e.stack.slice(0, 900), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

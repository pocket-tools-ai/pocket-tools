// What went wrong only when two things came at once, or one was slow: `node test/at-bad-moments.mjs chat ios`.
import assert from 'node:assert/strict'; import { open } from './drive.mjs';
import { quantityFrom } from '../recipes/ui/amounts.js';
const [tool, theme = 'ios'] = process.argv.slice(2);
// Only what is written: what is opened meanwhile has to be read.
const SLOW_TO_WRITE = '{ get delay() { return /createOperation|mutate/.test(new Error().stack) ? 1800 : 0; } }';

// Removes one while it is slow to write, and opens something else meanwhile.
const removeSlowlyAndGoElsewhere = async ({ run, click, button, sim, b }, { open, remove, confirm = 'Esborra', elsewhere, isThere }) => {
	await click('marta', open); await b.pause(500); await sim(SLOW_TO_WRITE); await click('marta', `.page-current ${remove}`); if (confirm) await button('marta', confirm);
	await click('marta', '.page-current .back'); await b.pause(300); await click('marta', `.page-current ${elsewhere}`); await b.pause(400); assert.ok(await run('marta', `return !!$('${isThere}')`), 'something else is open');
	await b.pause(2300); assert.ok(await run('marta', `return !!$('${isThere}')`), 'and it stays when the removal ends'); await sim('{}');
};
const typed = (t, who, selector, value) => t.run(who, 'const e = $(a[0]); e.value = a[1]; e.dispatchEvent(new w.Event("input", { bubbles: true }))', selector, value);
const written = (t, topicId, type) => t.run('marta', 'return (w.top.shared.ops.get(a[0]) ?? []).filter(o => o.type === a[1])', topicId, type);

const cases = {
	expenses: {
		async 'a slow removal'(t) { await t.op('marta', 'expenses/', 'add-expense', { title: 'Sopar', amount: 1000, payer: 'marta', among: ['marta', 'joan'], day: '2026-03-01' }); await removeSlowlyAndGoElsewhere(t, { open: '#entries a', remove: '#entry-remove', elsewhere: '#add-button', isThere: '#expense-popup' }); },
		async 'a name claimed after adding an expense, and while a form is open'(t) {
			const { op, click, type, until, run, b, allow } = t; await op('marta', 'expenses/', 'add-expense', { title: 'Sopar', amount: 3000, payer: 'marta', among: ['marta', 'name:Joan'], day: '2026-03-01' });
			await click('joan', '#add-button'); await type('joan', '#expense-title', 'Benzina'); await type('joan', '#expense-amount', '30'); await click('joan', '#expense-save'); await allow('joan'); await until('joan', "$('#balance')"); await until('joan', "$('#names-to-claim')");
			await click('marta', '#add-button'); await type('marta', '#expense-title', 'Taxi'); await type('marta', '#expense-amount', '20'); await op('joan', 'expenses/', 'claim-name', { name: 'Joan' }); await b.pause(400);
			assert.equal(await run('marta', 'return all("#among label").length'), 2, 'Joan is there once'); assert.ok(await run('marta', 'return all("#among input").every(e => e.checked)')); await click('marta', '#expense-save'); await allow('marta'); await b.pause(500);
			assert.deepEqual((await written(t, 'expenses/', 'add-expense')).at(-1).payload.among, ['joan', 'marta']); assert.ok(!(await run('joan', 'return !!$("#names-to-claim")'))); },
	},
	poll: {
		async 'a slow removal'(t) { await t.op('marta', 'polls/', 'add-poll', { question: 'A?', kind: 'text', options: ['a', 'b'], allowsSeveral: false }); await removeSlowlyAndGoElsewhere(t, { open: '#open-polls a', remove: '#poll-remove', elsewhere: '#add-button', isThere: '#poll-form' }); },
		async 'closing while a vote is written'(t) {
			const { op, click, run, sim, b, allow, until, button } = t; await op('marta', 'polls/', 'add-poll', { question: 'A?', kind: 'text', options: ['a', 'b'], allowsSeveral: false }); await click('marta', '#open-polls a'); const tap = i => run('marta', 'all("#options input")[a[0]].click()', i);
			await tap(0); await allow('marta'); await b.pause(500); await sim('{ delay: 1200 }'); await tap(1); await click('marta', '#poll-close'); await until('marta', "$('.toast.modal-in') && !$('.dialog.modal-in')"); await b.pause(2600); await sim('{}');
			await click('marta', '#poll-close'); await button('marta', 'Tanca'); await b.pause(500); const last = (await written(t, 'polls/', 'vote')).at(-1); assert.deepEqual((await written(t, 'polls/', 'close-poll'))[0].payload.votes, [last.hash]); },
	},
	pantry: {
		async 'a slow removal'(t) { for (const name of ['Llet', 'Ous']) await t.op('marta', 'items/', 'add-item', { name, quantity: 1, unit: 'l' }); await removeSlowlyAndGoElsewhere(t, { open: '.open-item', remove: '#item-remove', elsewhere: '#add-button', isThere: '#new-item' }); },
		async 'two who take some at once, and a field put back as it was'(t) {
			const { op, click, run, sim, type, b } = t; const item = await op('marta', 'items/', 'add-item', { name: 'Llet', quantity: 4, unit: 'l' }); await click('marta', '.open-item'); await typed(t, 'marta', '#item-quantity', '3'); await op('joan', 'items/', 'change-quantity', { item, by: -1 }); await b.pause(200);
			await run('marta', '$("#item-quantity").dispatchEvent(new w.Event("change", { bubbles: true }))'); await b.pause(1200); assert.equal(await run('marta', 'return $("#item-quantity").value'), '2');
			await sim('{ delay: 700 }'); await type('marta', '#item-unit', 'kg'); await b.pause(200); await type('marta', '#item-unit', 'l'); await b.pause(2200); assert.equal(await run('marta', 'return $("#item-unit").value'), 'l'); },
	},
	board: {
		async 'a slow removal'(t) { const [x, y] = [await t.op('marta', 'board/', 'add-card', { title: 'X', column: 'todo', position: 0 }), await t.op('marta', 'board/', 'add-card', { title: 'Y', column: 'todo', position: 1 })]; await removeSlowlyAndGoElsewhere(t, { open: `a[href="/card/${x}/"]`, remove: '#card-remove', elsewhere: `a[href="/card/${y}/"]`, isThere: '.page-current #card-title' }); },
		async 'a title put back, and the top one removed with the menu open'(t) {
			const { op, click, run, sim, type, b } = t; const card = (title, position) => op('marta', 'board/', 'add-card', { title, column: 'todo', position }); const [p] = [await card('P', 0)]; const y = [await card('X', 1), await card('Y', 2)][1]; await click('marta', `a[href="/card/${y}/"]`); await b.pause(500);
			await sim('{ delay: 900 }'); await type('marta', '.page-current [name=title]', 'Nou'); await type('marta', '.page-current [name=title]', 'Y'); await b.pause(2400); await sim('{}'); assert.equal(await run('marta', 'return $(".page-current [name=title]").value'), 'Y');
			await click('marta', '#card-move'); await op('joan', 'board/', 'remove-card', { card: p }); await b.pause(200); await run('marta', 'all(".actions-button, .popover .item-link, .menu .item-link").filter(e => e.textContent.trim().endsWith("A dalt de tot")).at(-1).click()'); await b.pause(500); await click('marta', '.page-current .back'); await b.pause(500);
			assert.deepEqual(await run('marta', 'return all(".page-current [data-column=todo] .card-content").map(e => e.firstChild.textContent.trim())'), ['Y', 'X']); },
	},
	calendar: { async 'a slow removal'(t) { const day = await t.run('marta', 'return new w.Date().toLocaleDateString("sv")'); await t.op('marta', 'events/', 'add-event', { title: 'Dentista', day }); await removeSlowlyAndGoElsewhere(t, { open: '.page-current a[href^="/event/"]:not([href*=new])', remove: '#event-remove', elsewhere: '#add-button', isThere: '.popup.modal-in' }); } },
	tasks: { async 'a slow removal'(t) { for (const text of ['Una', 'Dues']) await t.op('marta', 'items/', 'add-item', { text }); await removeSlowlyAndGoElsewhere(t, { open: '.page-current a[href^="/item/"]:not([href*=new])', remove: '#item-remove', elsewhere: '#add-button', isThere: '.popup.modal-in, .sheet-modal.modal-in' }); } },
	recipes: {
		async 'a slow removal, with a form open over another page'(t) { const add = title => t.op('marta', 'recipes/', 'add-recipe', { title, servings: 4, ingredients: [{ name: 'Farina', quantity: 200, unit: 'g' }], steps: [] }); const [one, two] = [await add('Una'), await add('Dues')]; await t.sim('{}');
			await removeSlowlyAndGoElsewhere(t, { open: `a[href="/recipe/${one}/"]`, remove: '#recipe-remove', elsewhere: `a[href="/recipe/${two}/"]`, isThere: '.page-current #recipe-edit' }); },
		async 'two who change for how many it is and how much'(t) {
			const { op, click, run, until, b } = t; const recipe = await op('marta', 'recipes/', 'add-recipe', { title: 'Coca', servings: 4, ingredients: [{ name: 'Farina', quantity: 200, unit: 'g' }], steps: [] });
			for (const who of ['marta', 'joan']) { await click(who, `.page-current a[href="/recipe/${recipe}/"]`); await b.pause(400); await click(who, '.page-current #recipe-edit'); await until(who, "$('#recipe-title')"); await b.pause(300); }
			for (let i = 0; i < 4; i++) await run('marta', '$("#recipe-form .stepper-button-plus").click()'); const setQuantity = (who, value) => run(who, 'const e = all("#ingredients-rows input")[1]; e.value = a[0]; e.dispatchEvent(new w.Event("input", { bubbles: true }))', value); await setQuantity('marta', '400'); await setQuantity('joan', '250');
			await click('marta', '#recipe-save'); await b.pause(500); await click('joan', '#recipe-save'); await b.pause(500); const last = (await written(t, 'recipes/', 'edit-recipe')).at(-1).payload; assert.deepEqual([last.servings, last.ingredients[0].quantity], [4, 250], 'what Joan had before their eyes'); },
		async 'what people type and what there is at home'({ run }) {
			for (const [text, quantity] of [['1.500', 1500], ['1.234,5', 1234.5], ['1.5', 1.5], ['1,5', 1.5], ['0.500', 0.5]]) assert.equal(quantityFrom(text), quantity, text);
			const atHomeOf = (ingredient, items) => run('marta', 'return w.eval("import(\'./at-home.js\')").then(m => m.atHomeOf(a[0], a[1]))', ingredient, items); const has = async (needed, there) => (await atHomeOf({ name: needed }, [{ name: there, quantity: 1 }])) !== null;
			for (const [one, many] of [['Taronja', 'Taronges'], ['Pastanaga', 'pastanagues'], ['Xampinyó', 'Xampinyons'], ['Ou', 'Ous'], ['Patata', 'Patates'], ['Vaca', 'Vaques'], ['Carabassa verda', 'carabasses verdes'], ['Pebre', 'pebre']]) assert.ok((await has(one, many)) && (await has(many, one)), `${one}, ${many}`);
			for (const [one, other] of [['Col', 'Cola'], ['Llet', 'Llet de coco'], ['Pa', 'Pasta']]) assert.ok(!(await has(one, other)) && !(await has(other, one)), `${one}, ${other}`);
			assert.equal((await atHomeOf({ name: 'Farina', quantity: 500, unit: 'grams' }, [{ name: 'Farina', quantity: 100, unit: 'g' }])).isEnough, false); },
	},
	bookings: {
		async 'a thing that arrives late goes first, and a third in the queue'(t) {
			const { op, sim, run, b } = t; const thing = name => ({ name, opens: '08:00', closes: '22:00', slotMinutes: 120 }); const laundry = await op('marta', 'bookings/', 'add-thing', thing('Bugaderia')); await b.pause(300); const isShown = 'return ($("#things .button-active") ?? $("#only-thing")).textContent.trim()'; assert.equal(await run('marta', isShown), 'Bugaderia');
			await sim('{ clock: { joan: -36e5 } }'); await op('joan', 'bookings/', 'add-thing', thing('Cotxe')); await b.pause(300); assert.equal(await run('marta', isShown), 'Bugaderia'); await sim('{}');
			const day = await run('marta', 'const e = new w.Date(); e.setDate(e.getDate() + 1); return e.toLocaleDateString("sv")'); const slot = { thing: laundry, day, start: '10:00' }; const first = await op('joan', 'bookings/', 'book-slot', slot);
			await run('joan', "const s = w.top.shared; s.ops.get('bookings/').push({ author: 'pere', type: 'book-slot', payload: a[0], blobs: [], rules: 'rules', hash: 'hashpere', timestamp: Date.now() * 1000 + 5e3, logId: 'pere', position: 0 }); s.newOps.forEach(l => l({ topicId: 'bookings/', logId: 'pere', author: 'pere', length: 1 }))", slot);
			await b.pause(100); await op('marta', 'bookings/', 'book-slot', slot); await b.pause(300); assert.match(await run('marta', 'return $(".lost").textContent'), /algú més abans/); await op('joan', 'bookings/', 'cancel-booking', { booking: first }); await b.pause(300); assert.match(await run('marta', 'return $(".lost").textContent'), /serà per a tu/); },
		async 'a long name is published once'(t) { const { b, run, op } = t; await b.execute(name => (window.identities = { marta: { name }, joan: { name: 'Joan' } }), `${'A'.repeat(39)} Puig`); await run('marta', 'w.top.shared.mayReadIdentity.set("marta", true)'); await op('marta', 'profiles/', 'set-profile', { name: 'Marta' }); for (let i = 0; i < 3; i++) { await run('marta', 'w.location.reload()'); await b.pause(1000); } assert.equal((await written(t, 'profiles/', 'set-profile')).length, 2); },
	},
	habits: {
		async 'a slow archive, and days in Catalan'(t) {
			const { run, op, until, b } = t; const topicId = await run('marta', 'return w.eval("import(\'./__api.js\')").then(api => api.createSpace("habits"))'); const [one, two] = [await op('marta', topicId, 'add-habit', { name: 'Llegir', weekdays: [1, 2, 3, 4, 5, 6, 7] }), await op('marta', topicId, 'add-habit', { name: 'Córrer', weekdays: [1, 2, 3, 4, 5, 6, 7] })];
			await run('marta', 'w.location.reload()'); await until('marta', "$('#today')"); await b.pause(500); await removeSlowlyAndGoElsewhere(t, { open: `a[href="/habit/${one}/"]`, remove: '#habit-archive', confirm: null, elsewhere: `a[href="/habit/${two}/"]`, isThere: '.page-current #habit-name' });
			assert.match(await run('marta', 'return all(".page-current .calendar-week-day").map(e => e.textContent.trim()).join(" ")'), /dl.* dt.* dc/); },
	},
	quiz: {
		async 'a host who sleeps, an answer that is lost and a game that makes no sense'(t) {
			const { op, run, click, until, button, b, sim } = t; const q = { text: '2+2?', answers: ['3', '4'], right: 1, seconds: 10 }; const quiz = await op('marta', 'quizzes/', 'add-quiz', { title: 'Sumes', questions: [q, q, q] }); await b.pause(300); await run('marta', 'const real = w.setInterval; w.setInterval = (f, ms, ...r) => real.call(w, () => { if (!w.asleep) f(); }, ms, ...r)');
			await click('marta', `.page-current a[href="/quiz/${quiz}/"]`); await click('marta', '.page-current #quiz-start'); await click('marta', '#permission #allow'); await until('joan', "$('.dialog.modal-in')"); await b.pause(300); await button('joan', 'Juga'); await click('joan', '#permission #allow'); await until('marta', "$('.page-current #go-on:not(.disabled)')");
			await click('marta', '.page-current #go-on'); await b.pause(800); await run('marta', 'w.asleep = true'); await b.pause(8000); await run('marta', 'w.asleep = false'); await until('joan', "all('.page-current .answer').some(e => !e.disabled)"); assert.ok(Number(await run('joan', 'return $(".page-current #seconds-left").textContent')) > 4, 'the time asleep is given back');
			await sim('{ fails: (m, _t, type, p) => m === "sendEphemeral" && type === "playing" && !!p.answered }'); await run('joan', 'all(".page-current .answer")[1].click()'); await b.waitUntil(() => run('joan', 'return $(".page-current #status")?.textContent.includes("no ha arribat a temps")'), { timeout: 15000, timeoutMsg: 'says that it did not arrive' }); await sim('{}');
			await click('marta', '.page-current #go-on'); await until('joan', "all('.page-current .answer').some(e => !e.disabled)"); await run('joan', 'all(".page-current .answer")[0].click()'); await b.pause(700); await until('marta', "$('.page-current #go-on')"); assert.equal(await run('joan', 'return $(".page-current #status").textContent.trim()'), 'No era aquesta');
			const lie = (sequence, phase) => run('joan', 'return w.eval("import(\'./__api.js\')").then(x => x.sendEphemeral("quizzes/", "game", a[0]))', { game: 'dolent', sequence, title: 'Trampa', phase, questionCount: 1 }); await lie(1, 'lobby'); await lie(2, 'question'); await b.pause(500); },
	},
	whiteboard: {
		async 'a second finger after a long line, and a line erased while it is written'(t) {
			const { op, click, run, sim, b, until } = t; const board = await op('marta', 'boards/', 'add-board', {}); await op('marta', 'boards/', 'add-stroke', { board, color: 'ink', width: 70, points: [[-300, -300], [300, -300], [300, 300], [-300, 300], [-300, -300]] }); await click('marta', '.open-board'); await b.pause(800);
			const box = () => run('marta', 'const c = $("#drawn"); const p = c.getContext("2d").getImageData(0, 0, c.width, c.height).data; let left = 1e9, right = -1; for (let i = 3; i < p.length; i += 4) if (p[i]) { const x = (i >> 2) % c.width; left = Math.min(left, x); right = Math.max(right, x); } return [left, right]');
			// Each finger's own moves, one after another, whatever a driver would do at once.
			const finger = (kind, pointerId, x, y) => run('marta', 'const c = $("#being-drawn"); c.setPointerCapture = () => {}; const r = c.getBoundingClientRect(); c.dispatchEvent(new w.PointerEvent("pointer" + a[0], { pointerId: a[1], pointerType: "touch", button: a[0] === "move" ? -1 : 0, clientX: r.left + r.width / 2 + a[2], clientY: r.top + r.height / 2 + a[3], bubbles: true }))', kind, pointerId, x, y);
			await click('marta', '#use-eraser'); await b.pause(200); const before = await box(); await finger('down', 1, -120, 150); for (const x of [-60, 0, 60, 120]) await finger('move', 1, x, 150); await finger('down', 2, -40, 220); await finger('move', 1, 121, 150); await b.pause(200); const after = await box(); assert.ok(before.every((x, i) => Math.abs(x - after[i]) < 8), `it stays: ${before} ${after}`); await finger('up', 1, 121, 150); await finger('up', 2, -40, 220);
			await click('marta', '#use-pen'); await sim('{ delay: 1000 }'); await finger('down', 1, -80, 150); for (const x of [-40, 0, 40, 80]) await finger('move', 1, x, 150); await finger('up', 1, 80, 150); await click('marta', '#use-eraser'); await finger('down', 1, 0, 110); for (const y of [130, 150, 170]) await finger('move', 1, 0, y); await finger('up', 1, 0, 170); await b.pause(3000); await sim('{}');
			const [drawn] = (await written(t, 'boards/', 'add-stroke')).slice(-1); assert.deepEqual((await written(t, 'boards/', 'erase-strokes')).flatMap(o => o.payload.strokes), [drawn.hash]);
			await click('marta', '#board-menu'); await op('marta', 'boards/', 'remove-board', { board }); await until('marta', "$('#removed')"); await run('marta', 'all(".actions-button, .popover-from-actions .item-link").filter(e => e.textContent.includes("Canvia el nom")).at(-1).click()'); await b.pause(400); },
	},
	battleship: {
		async 'a match opened again with the plus button, up to its end'(t) {
			const { b, run, click, allow, until } = t; const { cellsOfShips } = await import('../battleship/ui/fleet.js'); const statusIs = (who, text) => until(who, `$('.page-current #status')?.textContent.trim() === ${JSON.stringify(text)}`);
			const fleetOf = async who => cellsOfShips(await b.execute(who => [...window.shared.ops].filter(([id, ops]) => id.startsWith('fleets/') && ops[0]?.author === who).flatMap(([, ops]) => ops).at(-1).payload.ships, who)).flat();
			const openWithPlus = async () => { await click('marta', '#new-match'); await until('marta', "$('.popup .person')"); await b.pause(400); await click('marta', '.popup .person'); await b.pause(900); };
			await allow('marta'); await allow('joan'); await openWithPlus(); await click('marta', '.page-current #ready'); await statusIs('marta', 'Esperant Joan'); await click('joan', '#requests .match'); await until('joan', "$('.page-current #ready')"); await b.pause(500); await click('joan', '.page-current #ready'); await statusIs('joan', 'Et toca: tria on dispares');
			await click('marta', '.page-current .back'); await b.pause(500); await openWithPlus(); const [mine, theirs] = [await fleetOf('marta'), await fleetOf('joan')]; const water = [...Array(64).keys()].filter(cell => !mine.includes(cell));
			const shoot = async (who, cell) => { await statusIs(who, 'Et toca: tria on dispares'); await run(who, '$(`.page-current #their-sea [data-cell="${a[0]}"]`).click()', cell); await b.pause(120); await run(who, '$(".page-current #shoot").click()'); await b.pause(120); };
			for (const [i, cell] of theirs.entries()) { await shoot('joan', water[i]); await shoot('marta', cell); } await statusIs('marta', 'Has guanyat'); await statusIs('joan', 'Ha guanyat Marta Puig');
			const { query: matchesWith } = await import('../battleship/queries/matches-with/index.js'); const { query: promiseOf } = await import('../battleship/queries/promise-of/index.js'); const ops = await b.execute(() => [...window.shared.ops].find(([id]) => id.startsWith('pair/'))[1]); const winner = said => matchesWith({ other: 'joan' }, { me: () => 'marta', topic: () => '', operationsInOrder: () => said, query: (_name, fleet) => promiseOf(fleet) }).matches.at(-1).winner; assert.equal(winner(ops), 'marta'); assert.equal(winner(ops.filter(({ type, author }) => type !== 'reveal' || author !== 'marta')), null, 'who never shows their ships does not win'); },
	},
	race: { async 'two who look for company at once'(t) {
		const { allow, click, until, run, b, button } = t; for (const who of ['marta', 'joan']) { await allow(who); await click(who, '.circuit-card'); await until(who, "$('.page-current #race-with-others')"); } await b.pause(400); for (const who of ['marta', 'joan']) await run(who, '$(".page-current #race-with-others").click()');
		await b.waitUntil(async () => (await run('marta', 'return !!$(".dialog.modal-in")')) || (await run('joan', 'return !!$(".dialog.modal-in")')), { timeout: 8000, timeoutMsg: 'one of them is asked' }); await b.pause(1500); const asked = []; for (const who of ['marta', 'joan']) if (await run(who, 'return !!$(".dialog.modal-in")')) asked.push(who); assert.equal(asked.length, 1, `only one is asked: ${asked}`);
		await button(asked[0], 'Hi vaig'); for (const who of ['marta', 'joan']) await until(who, "all('.page-current #racers li').length === 2"); } },
	chat: (() => {
		const start = async ({ allow, until, b }) => { await allow('marta'); await allow('joan'); await until('marta', "w.top.shared.ops.get('people/')?.length >= 2"); await b.pause(400); };
		const chooseJoan = async ({ click, until, run, b }) => { await click('marta', '#add-button'); await until('marta', "$('#people li')"); await run('marta', 'all("#people li").find(r => r.textContent.includes("Joan")).querySelector("input").click()'); await b.pause(300); await click('marta', '#people-add'); };
		return {
			async 'what is typed while a message is sent, or put back if it could not be'(t) { const { until, b, sim, type, run, click } = t; await start(t); await chooseJoan(t); await until('marta', "$('.page-current #message-text')"); await b.pause(500); const field = () => run('marta', 'return $("#message-text").value');
				await sim('{ delay: 1000 }'); await type('marta', '#message-text', 'primer'); await run('marta', '$("#send").click()'); await b.pause(200); assert.equal(await field(), ''); await type('marta', '#message-text', 'segon'); await b.pause(1800); assert.equal(await field(), 'segon'); await sim('{ fails: m => m === "createOperation" }'); await click('marta', '#send'); await b.pause(300); assert.equal(await field(), 'segon');
				await sim('{ delay: 1000 }'); await run('marta', '$("#send").click()'); await b.pause(200); await click('marta', '.page-current .back'); await b.pause(1800); await sim('{}'); await chooseJoan(t); await until('marta', "$('.page-current #message-text')"); await b.pause(500); assert.equal(await b.execute(() => window.shared.members.size), 1, 'the conversation there was'); assert.equal(await run('marta', 'return all(".page-current .message").length'), 2); },
			async 'opening it when the app is slow to list the conversations'(t) { const { until, b, sim, run, op } = t; await start(t); await chooseJoan(t); await until('marta', "$('.page-current #message-text')"); const [topicId] = await b.execute(() => [...window.shared.members.keys()]);
				await sim('{ delay: 150 }'); await run('marta', 'w.location.reload()'); await until('marta', "$('.page-current .conversation')", 'the conversation is listed'); await sim('{}'); await op('joan', topicId, 'send', { text: 'Hola' }); await until('marta', "$('.page-current .conversation .item-text').textContent.includes('Hola')", 'and follows what comes'); },
			async 'an invite that fails'(t) { const { sim, b, run, click } = t; await start(t); await sim('{ fails: (m, _t, type) => m === "createOperation" && type === "invite" }'); await chooseJoan(t); await b.pause(700); assert.deepEqual((await b.execute(() => [...window.shared.members.values()])).flat().filter(({ member }) => member === 'joan'), [], 'not in without knowing it'); },
			async 'a link to one that the person is not in, and one that cannot be read'(t) { const { b, run, sim, click, until } = t; await start(t); await b.execute(() => window.shared.members.set('conversations/other', ['joan', 'x', 'y'].map(member => ({ member, access: 'manage' })))); for (const page of ['', 'group/', 'add/']) { await run('marta', 'w.location.href = `/chat/?as=marta&theme=${a[1]}&route=${a[0]}`', encodeURIComponent(`/conversation/${encodeURIComponent('conversations/other')}/${page}`), theme); await b.pause(1500); await until('marta', "$('#not-in')", `says it on ${page || 'its page'}`); } },
		};
	})(),
	photos: (() => {
		const start = async ({ allow, until, b }) => { await allow('marta'); await allow('joan'); await until('marta', "w.top.shared.ops.get('people/')?.length >= 2"); await b.pause(400); };
		const typeAlbum = async ({ click, until, type, run, b }, author) => { await click('marta', '#add-button'); await until('marta', "$('#new-album-name')"); await type('marta', '#new-album-name', 'Festa'); await run('marta', 'all("#people li").find(row => row.textContent.includes(a[0])).querySelector("input").click()', author ?? 'Joan'); await b.pause(200); };
		return {
			async 'someone who gives the bundle of another'(t) { const { b, sim, run } = t; await start(t); await b.execute(() => { for (const [topicId, type, payload] of [['people/', 'introduce', { bundle: 'bundle-of-joan' }], ['profiles/', 'set-profile', { name: 'Zoe' }]]) { window.shared.ops.get(topicId).push({ hash: type + 'false', author: 'false', logId: 'false', position: 0, timestamp: 1, type, payload, blobs: [], rules: 'rules' }); window.shared.newOps.forEach(l => l({ topicId, logId: 'false', author: 'false', length: 1 })); } }); await b.pause(200); await sim('{ delay: 60 }'); await typeAlbum(t, 'Zoe'); await run('marta', '$("#save").click()'); await b.pause(2500); assert.deepEqual((await b.execute(() => [...window.shared.members.values()])).flat().map(({ member }) => member), ['marta']); },
			async 'cancelling what is already being created'(t) { const { sim, run, b } = t; await start(t); await sim('{ delay: 500 }'); await typeAlbum(t); await run('marta', '$("#save").click()'); await b.pause(200); await run('marta', '$("#cancel").click()'); await b.pause(500); assert.ok(!(await run('marta', 'return $(".dialog.modal-in, .actions-modal.modal-in")')), 'there is nothing to discard any more'); await b.pause(3000); },
		};
	})(),
	documents: { async 'an emoji where the beginning is cut, and nothing left'(t) {
		const { until, b, run, allow, sim } = t; await b.pause(500); await run('marta', '$("#add-button").click()'); await allow('marta'); await until('marta', "$('#text')"); await b.pause(700);
		await sim('{ fails: (m, _t, _y, p) => m === "createOperation" && /[\\ud800-\\udbff](?![\\udc00-\\udfff])/.test(p.text ?? p.beginning ?? "") }'); await run('marta', 'w.focus(); $("#text").focus(); d.getSelection().selectAllChildren($("#text").lastChild); d.getSelection().collapseToEnd(); d.execCommand("insertText", false, a[0])', `${'a'.repeat(199)}😀 i molt més text`); await b.pause(17000);
		assert.deepEqual([(await written(t, 'documents/', 'describe-document')).length, (await written(t, 'documents/', 'describe-document'))[0]?.payload.beginning], [1, 'a'.repeat(199)]); await run('marta', '$("#text").focus(); d.getSelection().selectAllChildren($("#text")); d.execCommand("delete")'); await b.pause(400); assert.match(await run('marta', 'return w.getComputedStyle($("#text"), "::before").content'), /Escriu aquí/); } },
};

for (const [name, play] of Object.entries(cases[tool] ?? {})) {
	const t = await open(tool, theme);
	try { await t.b.pause(700); await play(t); assert.deepEqual(await t.errors(), []); console.log(tool, theme, name, 'good'); }
	catch (e) { console.log(tool, theme, name, 'FAILED', e.message.slice(0, 500), e.stack.match(/moments\.mjs:\d+:\d+/)?.[0], await t.errors()); process.exitCode = 1; }
	finally { await t.close(); }
}

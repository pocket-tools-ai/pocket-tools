import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('bookings', theme, { dark: !!dark }); const { b, ask, run, until, click, type, button, sim, op, allow, writeName } = t; const T = 'bookings/';
const written = kind => run('marta', 'return (w.top.shared.ops.get("bookings/") ?? []).filter(o => o.type === a[0]).map(o => ({ author: o.author, hash: o.hash, ...o.payload }))', kind);
const dayIn = count => run('marta', 'const e = new w.Date(); e.setDate(e.getDate() + a[0]); return e.toLocaleDateString("sv")', count);
const pickDay = async (who, index) => { await run(who, 'all(".page-current .calendar-day")[a[0]].click()', index); await b.pause(200); };
const pickThing = async (who, name) => { await run(who, 'all("#things button").find(e => e.textContent.trim() === a[0]).click()', name); await b.pause(200); };
const rowAt = start => `all('.page-current #slots li').find(e => e.textContent.includes('${start}\u00a0–'))`;
const says = (who, start, text) => until(who, `${rowAt(start)}?.textContent.includes('${text}')`, `${start} says ${text}`);
const tap = (who, start, times = 1) => run(who, `const e = ${rowAt(start)}.querySelector('a'); for (let i = 0; i < a[0]; i++) e.click()`, times).then(() => b.pause(450));
const called = who => run('marta', 'return (w.top.shared.called ?? []).filter(c => c.name === "events" && c.who === a[0]).map(c => c.input)', who);
// What the function gives other tools, on the operations there are, for one of them.
const eventsOf = async (who, from, to) => (await ask(who, 'events', { from, to })).events.map(({ id, ...event }) => (assert.match(id, /^hash/), event));
const none = () => b.execute(() => (window.answers = { events: () => ({ events: [] }) }));
const toastSays = (who, text) => until(who, `$('.toast.modal-in')?.textContent.includes('${text}')`);
const toTop = who => run(who, '$(".page-current .page-content").scrollTop = 0').then(() => b.pause(300));
try {
	await none(); await until('marta', "$('#empty')"); await until('joan', "$('#empty')"); await b.pause(300); await t.shot('empty');

	// Something to book: what is wrong is said, what slots it gives too, and a double tap saves one.
	const canSave = () => run('marta', 'return !$("#new-save").classList.contains("disabled")'); const problem = () => run('marta', 'return $(".item-input-error-message")?.textContent ?? null');
	await click('marta', '#add-button'); await until('marta', "$('#new-name')"); await b.pause(400); assert.ok(!(await canSave())); await t.shot('form-new');
	await click('marta', '#new-cancel'); await until('marta', "!$('#new-thing')"); await b.pause(400); await click('marta', '#add-button'); await until('marta', "$('#new-name')"); await b.pause(400);
	await type('marta', '#new-name', ' Bugaderia '); assert.ok(await canSave()); await type('marta', '#new-closes', '07:00'); assert.match(await problem(), /després/); assert.ok(!(await canSave()));
	await type('marta', '#new-closes', '09:00'); await type('marta', '#new-length', '120'); assert.match(await problem(), /No hi cap/); await t.shot('form-problem'); await type('marta', '#new-closes', '21:00');
	assert.equal(await problem(), null); assert.match(await run('marta', 'return $("#what-it-gives").textContent'), /6 torns.*18:00 –⁠ 20:00/); await type('marta', '#new-closes', '00:00'); assert.match(await run('marta', 'return $("#what-it-gives").textContent'), /8 torns.*22:00 –⁠ 00:00/); await t.shot('form');
	await click('marta', '#new-cancel'); await t.shot('discard'); await button('marta', 'Continua editant');
	await sim('{ fails: m => m === "createOperation" }'); await click('marta', '#new-save'); await toastSays('marta', 'No s’ha pogut desar'); assert.equal(await run('marta', 'return $("#new-name").value'), ' Bugaderia '); await sim('{ delay: 100 }');
	await run('marta', '$("#new-save").click(); $("#new-save").click()'); await until('marta', "!$('#new-thing')"); await b.pause(500); await sim('{}');
	const [laundry, ...others] = await written('add-thing'); assert.deepEqual(others, []); assert.deepEqual({ ...laundry, hash: 0 }, { author: 'marta', hash: 0, name: 'Bugaderia', opens: '08:00', closes: '00:00', slotMinutes: 120 });
	await until('joan', "$('#only-thing')?.textContent === 'Bugaderia'"); assert.ok(await run('joan', 'return !$("#thing-remove")'), 'only who added it removes it'); assert.ok(await run('joan', 'return $("#my-bookings").textContent.includes("Encara no en tens cap")'));

	// A free slot is booked with a tap, once though tapped three times; the others see whose it is.
	const tomorrow = await dayIn(1); assert.deepEqual(await called('marta'), [], 'only looking asks nothing'); for (const who of ['marta', 'joan']) await pickDay(who, 1); assert.equal(await run('marta', 'return all("#slots li").length'), 8);
	await sim('{ delay: 60 }'); await tap('marta', '10:00', 3); await allow('marta'); await sim('{}'); await says('marta', '10:00', 'Teu'); await says('joan', '10:00', 'Marta Puig'); await b.pause(300);
	assert.deepEqual((await written('book-slot')).map(({ hash, ...rest }) => rest), [{ author: 'marta', thing: laundry.hash, day: tomorrow, start: '10:00' }]); assert.deepEqual(await called('marta'), [{ from: tomorrow, to: tomorrow }]);
	assert.ok(await run('joan', `return !${rowAt('10:00')}.querySelector('a')`), 'what is taken is not tapped'); assert.ok(await run('marta', 'return $("#my-bookings").textContent.includes("Bugaderia, demà, 10:00 –⁠ 12:00")'));
	assert.equal(await run('marta', 'return all(".calendar-day-event").length'), 1); assert.equal(await run('joan', 'return all(".calendar-day-event").length'), 0);

	// What they have in other tools at that time warns before booking; what is at another time or all day does not.
	await b.execute(day => (window.answers = { events: () => ({ events: [{ title: 'Dentista <b>nou</b>', day, start: '12:30', end: '13:15' }, { title: 'Trucar', day, start: '14:00' }, { title: 'Aniversari', day }, { title: 'Un altre dia', day: '2020-01-01', start: '12:30' }] }) }), tomorrow);
	await tap('joan', '12:00'); await until('joan', "$('.dialog.modal-in')?.textContent.includes('Dentista <b>nou</b>, 12:30 –⁠ 13:15 (Menú setmanal)')"); assert.ok(!(await run('joan', 'return /Aniversari|Trucar|altre dia/.test($(".dialog.modal-in").textContent)'))); await t.shot('already-have'); await button('joan', 'Cancel·la'); await b.pause(300); await says('joan', '12:00', 'Lliure'); assert.equal((await written('book-slot')).length, 1);
	await tap('joan', '12:00'); await until('joan', "$('.dialog.modal-in')"); await b.pause(300); await button('joan', 'Reserva igualment'); await writeName('joan', 'Joan <i>Nadal i Puig de Vilafranca</i>'); await says('marta', '12:00', 'Joan <i>'); await b.pause(400); await tap('joan', '16:00'); await says('marta', '16:00', 'Joan'); await b.pause(300); await toTop('marta'); await t.shot('slots');
	// If they cannot answer, it is booked all the same; if it cannot be written, it is said.
	await sim('{ fails: m => m === "queryTools" }'); await tap('joan', '18:00'); await says('joan', '18:00', 'Teu'); await sim('{ fails: m => m === "createOperation" }'); await tap('joan', '20:00'); await toastSays('joan', 'No s’ha pogut desar'); await says('joan', '20:00', 'Lliure'); await sim('{}'); await none();

	// Taken while the question was open.
	await b.execute(day => (window.answers = { events: () => ({ events: [{ title: 'Teatre', day, start: '20:30' }] }) }), tomorrow); await tap('joan', '20:00'); await until('joan', "$('.dialog.modal-in')"); await op('marta', T, 'book-slot', { thing: laundry.hash, day: tomorrow, start: '20:00' }); await says('joan', '20:00', 'Marta'); await button('joan', 'Reserva igualment'); await toastSays('joan', 'mentrestant'); await says('joan', '20:00', 'Marta'); await none();

	// Both book the same one before seeing the other's: the first in order has it on both, and who lost is told.
	await op('marta', T, 'book-slot', { thing: laundry.hash, day: tomorrow, start: '22:00' }); await sim('{ clock: { joan: -36e5 } }'); await op('joan', T, 'book-slot', { thing: laundry.hash, day: tomorrow, start: '22:00' }); await sim('{}');
	await until('marta', "$('.lost')?.textContent.includes('demà, 22:00 –⁠ 00:00')"); assert.ok(await run('marta', 'return $(".lost").textContent.includes("Joan <i>Nadal i Puig de Vilafranca</i> l’havia reservat abans")')); await says('marta', '22:00', 'Joan'); await says('joan', '22:00', 'Teu'); assert.ok(await run('joan', 'return !$(".lost")')); await toTop('marta'); await b.pause(300); await t.shot('lost');
	assert.ok(await run('marta', 'return $("#my-bookings .badge").textContent === "2"'), 'what was lost is not among theirs');
	const starts = async who => (await eventsOf(who, tomorrow, tomorrow)).map(({ start }) => start).sort(); assert.deepEqual(await starts('marta'), ['10:00', '20:00'], 'only what is theirs'); assert.deepEqual(await starts('joan'), ['12:00', '16:00', '18:00', '22:00']); assert.deepEqual((await eventsOf('joan', tomorrow, tomorrow)).find(({ start }) => start === '22:00'), { title: 'Bugaderia', day: tomorrow, start: '22:00', end: '23:59' }); assert.deepEqual(await eventsOf('joan', '2020-01-01', '2020-01-31'), []);
	// Who had it frees it, and it is the other's.
	await tap('joan', '22:00'); await t.shot('freeing'); await button('joan', 'Allibera'); await says('joan', '22:00', 'Marta'); await says('marta', '22:00', 'Teu'); assert.ok(await run('marta', 'return !$(".lost")'));
	// Lost again, and no longer wanted.
	await sim('{ clock: { joan: 36e5 } }'); await op('joan', T, 'book-slot', { thing: laundry.hash, day: tomorrow, start: '22:00' }); await sim('{}'); await until('joan', "$('.lost')"); await b.pause(200); await click('joan', '.lost .link'); await until('joan', "!$('.lost')"); await says('joan', '22:00', 'Marta');
	// One booked twice by the same person is freed once.
	await op('marta', T, 'book-slot', { thing: laundry.hash, day: tomorrow, start: '22:00' }); await b.pause(200); await tap('marta', '22:00'); await button('marta', 'Allibera'); await says('joan', '22:00', 'Lliure');
	// A clock a year behind neither takes what is taken nor loses its own changes.
	await sim('{ clock: { joan: -365 * 864e5 } }'); await tap('joan', '22:00'); await says('marta', '22:00', 'Joan'); await tap('joan', '22:00'); await button('joan', 'Allibera'); await says('marta', '22:00', 'Lliure'); await tap('joan', '22:00'); await says('marta', '22:00', 'Joan'); await sim('{}');

	// All that the person has booked, in order, to free it from there.
	await tap('marta', '08:00'); await pickDay('marta', 3); await tap('marta', '14:00'); await says('marta', '14:00', 'Teu'); await toTop('marta'); await click('marta', '#my-bookings'); await until('marta', "all('.page-current #mine li').length === 4"); assert.deepEqual(await run('marta', 'return all("#mine .item-footer").slice(0, 3).map(e => e.textContent)'), ['Demà, 08:00 –⁠ 10:00', 'Demà, 10:00 –⁠ 12:00', 'Demà, 20:00 –⁠ 22:00']); await b.pause(400); await t.shot('mine');
	await sim('{ fails: m => m === "createOperation" }'); await run('marta', '$("#mine .button").click()'); await b.pause(500); await button('marta', 'Allibera'); await toastSays('marta', 'No s’ha pogut desar'); assert.equal(await run('marta', 'return all("#mine li").length'), 4); await sim('{}');
	await run('marta', '$("#mine .button").click()'); await b.pause(500); await button('marta', 'Allibera'); await until('marta', "all('#mine li').length === 3"); await says('joan', '08:00', 'Lliure'); await click('marta', '.page-current .back'); await until('marta', "$('.page-current[data-name=slots]')"); await b.pause(400);
	await toTop('joan'); await click('joan', '#my-bookings'); for (let left = 4; left > 0; left--) { await until('joan', `all('.page-current #mine li').length === ${left}`); await run('joan', '$("#mine .button").click()'); await b.pause(450); await button('joan', 'Allibera'); } await until('joan', "$('.page-current #none-mine')"); await b.pause(500); await t.shot('none-mine'); await click('joan', '.page-current .back'); await b.pause(500);

	// The weeks go forward, and back only as far as today.
	assert.ok(await run('joan', 'return $("#previous").classList.contains("disabled")')); await click('joan', '#next'); const inAWeek = await dayIn(8); assert.equal(await run('joan', 'return Number($(".calendar-day-selected").textContent)'), Number(inAWeek.slice(-2))); await click('joan', '#previous'); assert.ok(await run('joan', 'return $("#previous").classList.contains("disabled") && all(".calendar-day")[0].classList.contains("calendar-day-today")'));
	// Of today, what is over does not show.
	await pickDay('joan', 0); assert.ok(await run('joan', 'const now = new w.Date(); return all("#slots .item-title").every(e => (Number(e.textContent.trim().slice(-5, -3)) || 24) > now.getHours())')); await pickDay('joan', 1);

	// Several things: the one just added is on show, and each has its own slots.
	await click('joan', '#add-button'); await until('joan', "$('#new-name')"); await b.pause(400); await type('joan', '#new-name', 'Cotxe <b>'); await type('joan', '#new-opens', '08:00'); await type('joan', '#new-closes', '20:00'); await type('joan', '#new-length', '720'); await click('joan', '#new-save'); await until('joan', "$('#things .button-active')?.textContent === 'Cotxe <b>' && all('#slots li').length === 1"); await until('marta', "$('#things .button-active').textContent === 'Bugaderia'"); await b.pause(500); await toTop('joan'); await t.shot('two-things');
	await op('marta', T, 'add-thing', { name: 'Pista de pàdel municipal', opens: '09:00', closes: '21:00', slotMinutes: 90 }); await op('marta', T, 'add-thing', { name: 'Sala', opens: '09:00', closes: '21:00', slotMinutes: 60 }); await until('marta', "all('#things button').length === 4"); await pickThing('marta', 'Sala'); await pickDay('marta', 1); await tap('marta', '09:00'); await says('marta', '09:00', 'Teu'); await toTop('marta'); await t.shot('many-things'); await run('marta', '$(".page-current .page-content").scrollTop = 9999'); await b.pause(400); await t.shot('end-of-page');

	// Removed while the other was about to book it.
	const car = (await written('add-thing')).find(({ name }) => name.startsWith('Cotxe')); await b.execute(day => (window.answers = { events: () => ({ events: [{ title: 'Feina', day, start: '09:00', end: '17:00' }] }) }), tomorrow); await pickThing('marta', 'Cotxe <b>'); await tap('marta', '08:00'); await until('marta', "$('.dialog.modal-in')"); await op('joan', T, 'remove-thing', { thing: car.hash }); await until('marta', "all('#things button').length === 3"); await button('marta', 'Reserva igualment'); await toastSays('marta', 'esborrat'); await none();
	await assert.rejects(op('joan', T, 'remove-thing', { thing: laundry.hash })); await assert.rejects(op('joan', T, 'cancel-booking', { booking: (await written('book-slot'))[0].hash }));

	// Opened by its address, slowly, and only to look.
	const reopen = async (query, expr) => { await run('joan', 'w.location.href = "/bookings/?theme=" + a[0] + a[1]', theme, query); await until('joan', expr); };
	await sim('{ delay: 150 }'); await reopen('&as=joan&route=/mine/', "$('.page-current #none-mine')"); await sim('{}');
	await reopen('&readOnly=1', "w.location.search.includes('readOnly') && $('#slots')"); await b.pause(400); await pickDay('joan', 1); await says('joan', '10:00', 'Marta'); const before = (await written('book-slot')).length; await tap('joan', '14:00'); assert.equal((await written('book-slot')).length, before); assert.ok(await run('joan', 'return w.top.shared.offers > 0 && !$(".toast.modal-in") && !$("#my-bookings")')); await toTop('joan'); await t.shot('read-only');

	// Removing the last ones leaves it as at the start.
	await pickThing('marta', 'Sala'); await run('marta', '$("#thing-remove").click()'); await b.pause(500); await t.shot('removing'); await button('marta', 'Esborra'); await until('joan', "all('#things button').length === 2"); for (const { hash, name } of await written('add-thing')) if (!/Sala|Cotxe/.test(name)) await op('marta', T, 'remove-thing', { thing: hash }); await until('marta', "$('#empty')");
	const errors = await t.errors(); assert.deepEqual(errors, []); console.log('bookings', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('bookings', theme, 'FAILED', e.message.slice(0, 400), e.stack.split('\n').filter(l => l.includes('bookings.mjs')).join(), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

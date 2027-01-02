import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('poll', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op, allow, writeName } = t; const T = 'polls/';
const written = kind => run('marta', 'return (w.top.shared.ops.get("polls/") ?? []).filter(o => o.type === a[0]).map(o => ({ author: o.author, hash: o.hash, ...o.payload }))', kind);
const option = (who, index) => run(who, 'all(".page-current #options input")[a[0]].click()', index);
const ticked = who => run(who, 'return all(".page-current #options input").map((e, i) => e.checked ? i : -1).filter(i => i >= 0)');
const back = async who => { await click(who, '.page-current .back'); await until(who, "$('.page-current[data-name=polls]')"); await b.pause(400); };
const openPoll = async (who, hash) => { await click(who, `.page-current a[href="/poll/${hash}/"]`); await until(who, "$('.page-current #poll-title')"); await b.pause(400); };
const setInput = (who, index, text) => run(who, 'const e = all(".poll-option")[a[0]]; e.value = a[1]; e.dispatchEvent(new w.Event("input", { bubbles: true }))', index, text).then(() => b.pause(100));
const dayIn = days => run('marta', 'const e = new w.Date(); e.setDate(1); e.setMonth(e.getMonth() + 1); e.setDate(a[0]); return e.toLocaleDateString("sv")', days);
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty')"); await b.pause(300); await t.shot('empty');
	assert.ok(!(await run('marta', 'return $("#permission")')), 'only looking asks nothing');

	// A question with answers in text: a new empty one appears, and two alike cannot be saved.
	const canSave = () => run('marta', 'return !$("#poll-save").classList.contains("disabled")');
	await click('marta', '#add-button'); await until('marta', "$('#poll-question')"); await b.pause(400); assert.ok(!(await canSave())); await t.shot('form-new');
	await click('marta', '#poll-cancel'); await until('marta', "!$('#poll-form')"); await b.pause(400); await click('marta', '#add-button'); await until('marta', "$('#poll-question')"); await b.pause(400);
	const question = 'Què regalem a la Núria pels seus <b>quaranta</b> anys, que siguin ben celebrats?';
	await type('marta', '#poll-question', question); await setInput('marta', 0, 'Un llibre'); assert.ok(!(await canSave()), 'one answer is not enough');
	await setInput('marta', 1, ' Un llibre '); assert.ok(!(await canSave()), 'twice the same'); assert.ok(await run('marta', 'return $(".item-input-error-message").offsetHeight > 0')); assert.equal(await run('marta', 'return all(".poll-option").length'), 3); await t.shot('form-repeated');
	await setInput('marta', 1, 'Entrades per al teatre, amb sopar inclòs per a dues persones'); await setInput('marta', 2, 'Una planta'); assert.ok(await canSave());
	const enter = await run('marta', 'const [first, second] = all(".poll-option"); first.focus(); first.dispatchEvent(new w.KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); return d.activeElement === second'); assert.ok(enter, 'Enter goes to the next answer'); await t.shot('form-text');
	await click('marta', '#poll-cancel'); await t.shot('discard'); await button('marta', 'Continua editant');
	// What fails keeps what was written, and a double tap saves once.
	await run('marta', '$("#poll-save").click()'); await allow('marta'); await until('marta', "!$('#poll-form')"); await until('joan', "$('#open-polls').textContent.includes('<b>quaranta</b>')"); await b.pause(400);
	await click('marta', '#add-button'); await until('marta', "$('#poll-question')"); await b.pause(400); await type('marta', '#poll-question', 'Pizza?'); await setInput('marta', 0, 'Sí'); await setInput('marta', 1, 'No');
	await sim('{ fails: m => m === "createOperation" }'); await click('marta', '#poll-save'); await until('marta', "$('.toast.modal-in')"); assert.equal(await run('marta', 'return $("#poll-question").value'), 'Pizza?'); await sim('{ delay: 100 }');
	await run('marta', '$("#poll-save").click(); $("#poll-save").click()'); await until('marta', "!$('#poll-form')"); await b.pause(600); await sim('{}'); assert.equal((await written('add-poll')).length, 2, 'one, though tapped twice');
	const [present, pizza] = await written('add-poll'); assert.deepEqual(present.options, ['Un llibre', 'Entrades per al teatre, amb sopar inclòs per a dues persones', 'Una planta']); assert.equal(present.allowsSeveral, false);

	// One answer each, that can be changed, whatever the clocks say.
	await until('joan', "all('#open-polls .text-color-primary').length === 2"); for (const who of ['marta', 'joan']) await openPoll(who, present.hash);
	assert.ok(await run('joan', 'return !$(".page-current #poll-close") && !$(".page-current #poll-remove")'), 'only its author closes and removes it');
	await option('joan', 0); await writeName('joan', 'Joan <i>'); await until('marta', "$('#options li').textContent.includes('Joan <i>')"); await option('marta', 2); await until('joan', "all('#options li')[2].textContent.includes('Marta Puig')");
	await sim('{ clock: { joan: -365 * 864e5 } }'); await option('joan', 2); await until('marta', "all('#options li')[2].textContent.includes('Joan <i>')"); assert.ok(!(await run('marta', 'return $("#options li").textContent.includes("Joan")')), 'the vote moved'); await sim('{}'); assert.deepEqual(await ticked('joan'), [2]);
	await b.pause(400); await t.shot('voting');
	// A vote that fails goes back to the one there was.
	await sim('{ fails: m => m === "createOperation" }'); await option('joan', 1); await until('joan', "$('.toast.modal-in')"); assert.deepEqual(await ticked('joan'), [2]); await sim('{}');

	// Closing counts the votes it names: one that comes later, from a clock set back, changes nothing.
	await click('marta', '#poll-close'); await t.shot('closing'); await button('marta', 'Tanca'); await until('joan', "$('#winners')?.textContent.includes('Una planta')"); assert.equal((await written('close-poll'))[0].votes.length, 2);
	await sim('{ clock: { joan: -365 * 864e5 } }'); await op('joan', T, 'vote', { poll: present.hash, options: [0] }); await sim('{}'); await b.pause(300); assert.ok(await run('marta', 'return $("#winners").textContent.includes("amb 2 vots") && !$("#options")'));
	await b.pause(300); await t.shot('closed'); await assert.rejects(op('joan', T, 'close-poll', { poll: pizza.hash, votes: [] })); for (const who of ['marta', 'joan']) await back(who);
	assert.ok(await run('joan', 'return $("#closed-polls").textContent.includes("Una planta") && all("#open-polls li").length === 1'));

	// Days, picked in a month, with several answers.
	await click('marta', '#add-button'); await until('marta', "$('#poll-question')"); await b.pause(400); await type('marta', '#poll-question', 'Quin dia fem el sopar?'); await click('marta', '#kind-days'); await click('marta', '#next-month'); await b.pause(500);
	for (const day of [20, 13, 14, 15, 15]) await run('marta', 'all("#poll-days .calendar-month-current .calendar-day:not(.calendar-day-prev):not(.calendar-day-next)").find(e => Number(e.dataset.day) === a[0]).click()', day); await b.pause(200);
	await run('marta', '$("#poll-several").click()'); await b.pause(300); await t.shot('form-days'); await run('marta', '$("#poll-form .page-content").scrollTop = 9999'); await b.pause(300); if (theme === 'md') assert.equal(await run('marta', 'return w.getComputedStyle($("#poll-form .navbar-bg")).opacity'), '1', 'the bar covers what passes under it'); await t.shot('form-days-end'); await click('marta', '#poll-save'); await until('marta', "!$('#poll-form')");
	const dinner = (await written('add-poll')).at(-1); const days = [await dayIn(13), await dayIn(14), await dayIn(20)]; assert.deepEqual(dinner.options, days); assert.equal(dinner.allowsSeveral, true);
	await b.pause(400); for (const who of ['marta', 'joan']) await openPoll(who, dinner.hash);
	// Ticked one after the other before the first comes back: both count.
	await sim('{ delay: 400 }'); await option('joan', 0); await option('joan', 1); await b.pause(1500); assert.deepEqual(await ticked('joan'), [0, 1]); await option('marta', 1); await option('marta', 2); await option('marta', 2); await b.pause(1500); await sim('{}'); assert.deepEqual(await ticked('marta'), [1]); assert.deepEqual((await written('vote')).at(-1).options, [1]);

	// What the person has on those days, only when asked, and from which tool.
	const called = name => run('marta', 'return (w.top.shared.called ?? []).filter(c => c.name === a[0])', name); assert.deepEqual(await called('events'), []);
	await b.execute(() => (window.shared.called = [])); await sim('{ fails: m => m === "queryTools" }'); await click('marta', '#look-at-my-days'); await until('marta', "$('.toast.modal-in')?.textContent.includes('ho ha pogut dir')"); await sim('{}');
	await b.execute(() => (window.answers = { events: () => { throw new Error('no') } })); await b.pause(2700); await click('marta', '#look-at-my-days'); await until('marta', "$('.toast.modal-in')?.textContent.includes('ho ha pogut dir')"); assert.ok(await run('marta', 'return !!$("#look-at-my-days")'), 'it can be asked again');
	await b.execute(() => (window.shared.called = [])); await b.execute(day => (window.answers = { events: () => ({ events: [{ title: 'Teatre', day, start: '20:00', end: '22:00' }, { title: 'Aniversari de <b>l’avi</b>', day }] }) }), days[0]);
	await click('marta', '#look-at-my-days'); await until('marta', "$('#options li').textContent.includes('Teatre, 20:00 – 22:00 (Menú setmanal)') && all('#options li')[1].textContent.includes('No hi tens res')"); assert.deepEqual((await called('events')).map(c => c.input), [{ from: days[0], to: days[2] }]);
	await run('marta', '$(".page-current .page-content").scrollTop = 0'); await b.pause(2600); await t.shot('days');

	// Closed, the day goes to their calendar once.
	await click('marta', '#poll-close'); await button('marta', 'Tanca'); await until('marta', `$('#add-${days[1]}')`); await b.pause(300); await t.shot('days-closed');
	await sim('{ fails: m => m === "mutateTool" }'); await click('marta', `#add-${days[1]}`); await until('marta', "$('.toast.modal-in')?.textContent.includes('apuntar')"); assert.deepEqual(await called('add-event'), []); await sim('{ delay: 100 }');
	await run('marta', 'const e = $(a[0]); e.click(); e.click()', `#add-${days[1]}`); await until('marta', `$('#add-${days[1]}').textContent.includes('Ja és')`); await sim('{}'); assert.deepEqual((await called('add-event')).map(c => c.input), [{ title: 'Quin dia fem el sopar?', day: days[1] }]);
	for (const who of ['marta', 'joan']) await back(who);

	// Even, and removed while the other has it open.
	await op('marta', T, 'vote', { poll: pizza.hash, options: [0] }); await op('joan', T, 'vote', { poll: pizza.hash, options: [1] }); await until('joan', "$('#open-polls').textContent.includes('Empat')"); await op('joan', T, 'add-poll', { question: 'Qui porta les postres?', kind: 'text', options: ['Marta', 'Joan'], allowsSeveral: false }); await until('marta', "$('#open-polls .text-color-primary')"); await b.pause(300); await t.shot('list');
	await openPoll('joan', pizza.hash); await openPoll('marta', pizza.hash); await click('marta', '.page-current #poll-remove'); await t.shot('removing'); await button('marta', 'Esborra'); await until('marta', "$('.page-current[data-name=polls]')"); await until('joan', "$('.page-current #removed')"); await b.pause(500); await t.shot('removed');

	// Days that end even, one of them the 11th; and leaving while another tool is still answering.
	const [eleventh, twelfth] = [await dayIn(11), await dayIn(12)]; const walk = await op('joan', T, 'add-poll', { question: 'Quan anem d’excursió?', kind: 'days', options: [twelfth, eleventh], allowsSeveral: true }); await click('joan', '.page-current .back'); await b.pause(500); await openPoll('joan', walk);
	await sim('{ delay: 700 }'); await run('joan', '$("#look-at-my-days").click()'); await click('joan', '.page-current .back'); await b.pause(1200); await sim('{}'); await openPoll('joan', walk);
	await option('joan', 0); await option('joan', 1); await until('joan', "$('#about').textContent.includes('Ha votat 1 persona')"); await click('joan', '#poll-close'); await button('joan', 'Tanca'); await until('joan', "all('#winners li').length === 2 && $('#winners').textContent.includes('Ha empatat amb 1 vot')"); assert.ok(await run('joan', 'return $(a[0]).textContent.startsWith("Posa l’11 ")', `#add-${eleventh}`)); await b.pause(300); await t.shot('even');
	const nobody = await op('joan', T, 'add-poll', { question: 'iPad o portàtil?', kind: 'text', options: ['iPad', 'portàtil'], allowsSeveral: false }); await op('joan', T, 'close-poll', { poll: nobody, votes: [] }); await until('marta', "$('#closed-polls').textContent.includes('Ningú no hi va votar')"); await openPoll('marta', nobody); assert.ok(await run('marta', 'return $("#results").textContent.includes("iPad") && !$("#winners")')); await t.shot('nobody');

	// Opened by its address, slowly, and only to look.
	const deep = async (query, expr) => { await run('joan', 'w.location.href = "/poll/?theme=" + a[0] + a[1]', theme, query); await until('joan', expr); };
	await sim('{ delay: 150 }'); await deep(`&as=joan&route=/poll/${dinner.hash}/`, "$('.page-current #winners')"); await deep(`&as=joan&route=/poll/${pizza.hash}/`, "$('.page-current #removed')"); await sim('{}');
	const dessert = (await written("add-poll")).find(p => p.question.includes("postres")).hash; await deep(`&readOnly=1&route=/poll/${dessert}/`, "w.location.search.includes('readOnly') && $('.page-current #options')"); await b.pause(400); await option('joan', 0); await b.pause(300); assert.deepEqual(await ticked('joan'), []); assert.ok(await run('joan', 'return w.top.shared.offers > 0 && !$(".toast.modal-in")')); await t.shot('read-only');
	const errors = await t.errors(); assert.deepEqual(errors, []); console.log('poll', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('poll', theme, 'FAILED', e.message.slice(0, 400), e.stack.split('\n').filter(l => l.includes('poll.mjs')).join(), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

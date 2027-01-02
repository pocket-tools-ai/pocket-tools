import assert from 'node:assert/strict'; import { open } from './drive.mjs';
import { query as debts } from '../expenses/queries/debts/index.js'; import { query as ledger } from '../expenses/queries/ledger/index.js'; import { centsFrom, splitEqually } from '../expenses/ui/money.js';

// ---- The sums ----
assert.deepEqual(splitEqually(1000, ['c', 'a', 'b']), [['a', 334], ['b', 333], ['c', 333]], 'the same whatever the order');
for (const [typed, cents] of [['12,5', 1250], ['12.50', 1250], ['1.234,56', 123456], ['1.234', 123400], ['12 €', 1200], [',5', 50], ['12,', 1200], ['0', null], ['', null], [',', null], ['-3', null], ['12,505', null], ['1,2,3', null], ['pa', null], ['99999999', null], ['19,99', 1999], ['1.15', 115]]) assert.equal(centsFrom(typed), cents, `«${typed}»`);
const debtsOf = ledger => debts({}, { query: () => JSON.parse(JSON.stringify(ledger)) });
const settles = balances => { const left = new Map(Object.entries(balances)); const { payments } = debtsOf({ lastPayments: [], entries: Object.entries(balances).map(([person, amount]) => ({ isExpense: false, from: person, to: 'nobody', amount })) }); for (const { from, to, amount } of payments) { assert.ok(amount > 0 && left.get(from) < 0 && left.get(to) > 0); left.set(from, left.get(from) + amount); left.set(to, left.get(to) - amount); } assert.ok([...left.values()].every(balance => balance === 0)); return payments.length; };
assert.equal(settles({}), 0); assert.equal(settles({ a: 6, b: 5, c: -4, d: -2, e: -5 }), 3, 'paying the largest first would take four');
assert.equal(settles({ a: 3, b: 3, c: 2, d: 2, e: -5, f: -5 }), 4); assert.equal(settles(Object.fromEntries([...'abcdefghijklmn'].map((person, index) => [person, index < 7 ? index + 1 : 6 - index]))), 7, 'too many to try every group, and still even');
const T = 'expenses/';
// Two write the same payment down, one of them takes theirs back, and a name turns out to be someone.
const pays = (hash, author, after) => ({ hash, author, type: 'add-payment', payload: { from: 'name:Pere', to: 'marta', amount: 500, day: '2026-03-14', ...(after && { after }) } }); const twice = [pays('p1', 'pere'), pays('p2', 'marta')];
const balanceOf = (ops, person) => debtsOf(ledger({}, { topic: () => T, operationsInOrder: () => ops })).balances[person] ?? 0; assert.equal(balanceOf(twice, 'marta'), -500); assert.equal(balanceOf([...twice, pays('p3', 'pere', 'p2')], 'marta'), -1000); assert.equal(balanceOf([...twice, { type: 'remove-entry', payload: { entry: 'p2' } }], 'marta'), 0);
assert.equal(balanceOf([...twice, { type: 'claim-name', author: 'pere', payload: { name: 'Pere' } }, { type: 'claim-name', author: 'joan', payload: { name: 'Pere' } }], 'pere'), 500);

const [theme, dark] = process.argv.slice(2); const t = await open('expenses', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op, allow, writeName, ask } = t;
// As it is read: without the initials under the pictures, and money has a space that does not break.
const text = (who, selector) => run(who, 'all(".avatar").forEach(e => e.style.visibility = "hidden"); const said = $(a[0])?.innerText.replace(/\\s+/g, " ").trim(); all(".avatar").forEach(e => e.style.visibility = ""); return said', selector);
const says = async (who, selector, expected) => { let said; const isSaid = async () => (said = await text(who, selector))?.includes(expected); await b.waitUntil(isSaid, { timeout: 8000 }).catch(() => assert.fail(`${who} ${selector}: «${said}», not «${expected}»`)); };
const written = kind => run('marta', 'return w.top.shared.ops.get("expenses/").filter(o => o.type === a[0])', kind);
const last = async kind => (await written(kind)).at(-1);
const openEntry = async (who, title) => { await until(who, `all('.page-current #entries a').some(e => e.textContent.includes('${title}'))`); await run(who, 'all(".page-current #entries a").find(e => e.textContent.includes(a[0])).click()', title); await until(who, "$('.page-current[data-name=entry]')"); await b.pause(500); };
const back = async who => { await click(who, '.page-current .back'); await until(who, "$('.page-current[data-name=overview]')"); await b.pause(500); };
const tick = (who, name) => run(who, 'all("#among label").find(e => e.querySelector(".item-title").textContent.trim() === a[0]).querySelector("input").click()', name).then(() => b.pause(150));
const addSomeone = async (who, name) => { await click(who, '#add-someone'); await until(who, "$('.dialog.modal-in input')"); await b.pause(300); await type(who, '.dialog input', name); await t.shot('someone'); await button(who, 'Desa'); };
const fill = async (who, title, amount) => { await type(who, '#expense-title', title); await type(who, '#expense-amount', amount); };
const isOff = who => run(who, 'return $("#expense-save").classList.contains("disabled")');
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty')"); await b.pause(400); await t.shot('empty'); assert.ok(!(await run('marta', 'return $("#permission")')), 'only looking asks nothing');

	// The first expense, with two who are only names yet.
	await click('marta', '#add-button'); assert.ok(await isOff('marta'), 'nothing to save yet');
	await fill('marta', 'Sopar al port', '48,505'); assert.ok(await isOff('marta')); await says('marta', '#expense-popup', 'com ara 12,50'); await t.shot('form-problem');
	await type('marta', '#expense-amount', '50'); await addSomeone('marta', '  Pere '); await addSomeone('marta', 'Joan'); await addSomeone('marta', 'pere'); assert.equal(await run('marta', 'return all("#among label").length'), 3, 'the same name is the same person');
	await says('marta', '#among', '16,67 €'); for (const name of ['Tu', 'Pere', 'Joan']) await tick('marta', name); await until('marta', "$('#nobody')"); assert.ok(await isOff('marta'), 'shared by nobody'); await run('marta', '$("#nobody").scrollIntoView()'); await t.shot('form-nobody'); for (const name of ['Tu', 'Pere', 'Joan']) await tick('marta', name); assert.equal(await run('marta', 'return $("#expense-title").value'), 'Sopar al port', 'redrawing leaves what is typed'); await t.shot('form');
	await sim('{ delay: 200 }'); await run('marta', '$("#expense-save").click(); $("#expense-save").click()'); await allow('marta'); await until('marta', "$('#debts')"); await sim('{}'); assert.equal((await written('add-expense')).length, 1, 'one, though tapped twice');
	const dinner = await last('add-expense'); assert.deepEqual([dinner.payload.amount, dinner.payload.payer, dinner.payload.among], [5000, 'marta', ['marta', 'name:Joan', 'name:Pere']]);
	await says('marta', '#balance', 'T’han de pagar 33,33 €'); await says('marta', '#debts', 'Joan t’ha de pagar 16,67 €'); await says('marta', '#entries', 'Avui Sopar al port Has pagat tu 50,00 €');

	// Joan opens it later, and says which of them he is.
	await until('joan', "$('#names-to-claim')"); assert.ok(!(await run('joan', 'return $("#balance")')), 'nothing is his yet'); await b.pause(300); await t.shot('claim'); await run('joan', 'all("#names-to-claim a").find(e => e.textContent === "Joan").click()'); await b.pause(500); await t.shot('claim-dialog'); await button('joan', 'Soc jo');
	await says('joan', '#balance', 'Has de pagar 16,67 €'); await says('joan', '#debts', 'Has de pagar 16,67 € a Marta Puig'); assert.ok(!(await run('joan', 'return $("#names-to-claim")')));
	// Someone else who says to be the same one changes nothing: the first counts.
	await op('marta', T, 'claim-name', { name: 'Joan' }); await b.pause(200); await says('joan', '#balance', '16,67 €');

	// He adds one: whoever has the tool and whoever is a name are all in it, once each.
	await click('joan', '#add-button'); await until('joan', "all('#among label').length === 3"); await fill('joan', 'Benzina', '30'); await sim('{ fails: method => method === "createOperation" }'); await click('joan', '#expense-save'); await writeName('joan', 'Joan'); await b.pause(300); assert.equal(await run('joan', 'return $("#expense-title").value'), 'Benzina', 'what failed is still there'); await t.shot('failed-write'); 
	await sim('{ fails: (method, topic) => method === "createOperation" && topic === "expenses/" }'); await click('joan', '#expense-save'); await until('joan', "$('.dialog.modal-in input')"); await type('joan', '.dialog input', 'Joan'); await button('joan', 'Desa'); await says('joan', 'body', 'No s’ha pogut desar'); assert.equal(await run('joan', 'return $("#expense-amount").value'), '30'); await sim('{}'); await click('joan', '#expense-save');
	await until('marta', "$('#entries').textContent.includes('Benzina')"); await says('marta', '#entries', 'Benzina Ha pagat Joan 30,00 €'); await says('marta', '#balance', '23,33 €'); await says('joan', '#balance', 'T’han de pagar 3,33 €'); await b.pause(3000); await t.shot('overview');

	// Its page, and changing it at once from both: each keeps what they changed, whatever their clocks say.
	await sim('{ clock: { joan: 365 * 864e5 } }'); await op('joan', T, 'edit-expense', { expense: dinner.hash, amount: 6000 }); await openEntry('marta', 'Sopar'); await says('marta', '#shares', 'Tu 20,00 € Joan 20,00 € Pere 20,00 €'); await t.shot('expense');
	await click('marta', '#entry-edit'); await until('marta', "$('#expense-amount').value === '60,00'"); await b.pause(400); await t.shot('edit'); await op('joan', T, 'edit-expense', { expense: dinner.hash, title: 'Sopar de peix' }); assert.equal(await run('marta', 'return $("#expense-title").value'), 'Sopar al port'); await type('marta', '#expense-amount', '66'); await tick('marta', 'Pere'); await type('marta', '#expense-day', '2026-03-14'); await click('marta', '#expense-save'); await says('joan', '#entries', 'Sopar de peix'); await says('joan', '#entries', '66,00 €'); assert.deepEqual(Object.keys((await last('edit-expense')).payload).sort(), ['after', 'among', 'amount', 'day', 'expense']); await says('marta', '#shares', 'Tu 33,00 € Joan 33,00 €'); await sim('{}');
	// Nothing changed is nothing written, and leaving with something changed asks.
	const edits = (await written('edit-expense')).length; await click('marta', '#entry-edit'); await b.pause(300); await click('marta', '#expense-save'); await until('marta', "!$('#expense-popup')"); assert.equal((await written('edit-expense')).length, edits); await b.pause(300); await click('marta', '#entry-edit'); await type('marta', '#expense-title', 'Una altra cosa'); await click('marta', '#expense-cancel'); await t.shot('discard'); await button('marta', 'Continua editant'); assert.ok(await run('marta', 'return !!$("#expense-title")')); await click('marta', '#expense-cancel'); await button('marta', 'Descarta'); await until('marta', "!$('#expense-popup')"); await b.pause(300); await back('marta');

	// Joan owes 33 - 20 = 13 and Pere 10, all to Marta. Both write the same payment down before either sees the other's: it is one.
	await says('marta', '#balance', '23,00 €'); const settle = who => run(who, 'all(".page-current #debts a").find(e => /Joan t|Has de/.test(e.textContent)).click()').then(() => b.pause(500)); await settle('joan'); await settle('marta'); await t.shot('settle'); await button('joan', 'Salda'); await button('marta', 'Salda'); await says('joan', '#balance', 'Estàs en paus'); await says('marta', '#balance', '10,00 €'); assert.equal((await written('add-payment')).length, 2); assert.equal(await run('marta', 'return all("#entries li").filter(e => e.textContent.includes("Pagament")).length'), 1); await b.pause(300); await t.shot('settled');
	// The same again later is another one.
	await op('joan', T, 'add-expense', { title: 'Cafès', amount: 2600, payer: 'marta', among: ['marta', 'joan'], day: '2026-03-15' }); await says('joan', '#balance', 'Has de pagar 13,00 €'); await settle('joan'); await run('joan', 'const settles = all(".dialog-button").at(-1); settles.click(); settles.click()'); await says('joan', '#balance', 'Estàs en paus'); assert.equal(await run('marta', 'return all("#entries li").filter(e => e.textContent.includes("Pagament")).length'), 2);

	// What the person's other tools are told is what the page says.
	assert.deepEqual(await ask('marta', 'balances', {}), { balances: [{ name: 'Pere', amount: 10, currency: 'EUR' }] }); assert.deepEqual(await ask('joan', 'balances', {}), { balances: [] });
	const { expenses } = await ask('joan', 'expenses', { from: '2026-03-01', to: '2026-03-14' }); assert.deepEqual({ expenses: expenses.map(({ id, ...expense }) => (assert.match(id, /^hash/), expense)) }, { expenses: [{ title: 'Sopar de peix', day: '2026-03-14', amount: 66, currency: 'EUR', share: 33, paid_by: 'Marta Puig', by_the_person: false }] });

	// A payment has a page too, and undoing it brings the debt back, to both.
	await openEntry('joan', 'Has pagat a\u00a0Marta'); await openEntry('marta', 'Sopar'); await t.shot('payment'); await click('joan', '.page-current #entry-remove'); await t.shot('remove'); await button('joan', 'Esborra'); await says('joan', '.page-current #balance', 'Has de pagar 13,00 €');
	// Removed while someone reads it, or edits it.
	await click('marta', '#entry-edit'); await type('marta', '#expense-title', 'Tard'); await op('joan', T, 'remove-entry', { entry: dinner.hash }); await b.pause(300); await click('marta', '#expense-save'); await says('marta', 'body', 'Algú ho ha esborrat mentre ho editaves'); await click('marta', '#expense-cancel'); await button('marta', 'Descarta'); await until('marta', "$('.page-current #removed')"); await b.pause(300); await t.shot('removed'); await back('marta');

	// A payment that could not be written down changes nothing.
	await sim('{ fails: method => method === "createOperation" }'); const before = await text('joan', '.page-current #balance'); await run('joan', '$(".page-current #debts a").click()'); await b.pause(400); await button('joan', 'Salda'); await says('joan', 'body', 'No s’ha pogut desar'); assert.equal(await text('joan', '.page-current #balance'), before); await sim('{}');

	// A longer trip, with names that are markup or long.
	for (const [title, amount, payer, day] of [['Lloguer de la casa rural amb jardí i barbacoa per a tot el cap de setmana', 48000, 'name:Anna Maria Puigdomènech i Casademunt', '2026-03-13'], ['Entrades <b>museu</b>', 5400, 'name:<i>Lluís</i>', '2026-03-14'], ['Supermercat', 8735, 'joan', '2025-12-30']]) await op('joan', T, 'add-expense', { title, amount, payer, among: ['joan', 'marta', 'name:<i>Lluís</i>', 'name:Anna Maria Puigdomènech i Casademunt', 'name:Pere'], day });
	await says('marta', '#entries', '<b>museu</b>'); await b.pause(3000); await t.shot('trip'); await run('marta', 'all("#debts a").find(e => e.textContent.includes("<i>")).click()'); await b.pause(500); await says('marta', '.dialog', '<i>Lluís</i>'); await button('marta', 'Cancel·la'); await run('marta', '$(".page-current .page-content").scrollTop = 420'); await openEntry('joan', 'Lloguer'); await t.shot('trip-below');

	const go = async (query, expression) => { await run('joan', 'w.location.href = "/expenses/?theme=" + a[0] + a[1]', theme, query); await until('joan', expression); };
	await sim('{ delay: 150 }'); await go(`&as=joan&route=/entry/${dinner.hash}/`, "$('.page-current #removed')"); await go(`&as=joan&route=/entry/${dinner.hash}/edit/`, "$('#expense-popup #removed')"); const { hash } = await last('add-expense'); await go(`&as=joan&route=/entry/${hash}/`, "$('#entry-title')?.textContent.includes('Supermercat')"); await sim('{}');
	await go('&readOnly=1', "w.location.search.includes('readOnly') && $('#entries li')"); assert.ok(await run('joan', 'return !$("#balance") && !$("#names-to-claim")')); await b.pause(400); await t.shot('read-only'); await t.addingOffersTheApp('joan'); await run('joan', '$("#debts a").click()'); await b.pause(400); await button('joan', 'Salda'); assert.ok(await run('joan', 'return w.top.shared.offers > 0 && !$(".toast.modal-in")'));
	const errors = await t.errors(); assert.deepEqual(errors, []); console.log('expenses', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('expenses', theme, 'FAILED', e.message.slice(0, 400), e.stack.match(/expenses\.mjs:\d+:\d+/)?.[0], await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

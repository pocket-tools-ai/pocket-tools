import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('recipes', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op } = t; const T = 'recipes/';
const goTo = (who, query = '') => run(who, 'w.location.href = "/recipes/?as=" + who + "&theme=" + a[0] + a[1]', theme, query);
const text = (who, selector) => run(who, 'return $(a[0])?.textContent.replace(/\\s+/g, " ").trim() ?? null', selector);
const ops = kind => run('marta', 'return w.top.shared.ops.get("recipes/").filter(o => o.type === a[0])', kind);
const called = name => run('marta', 'return (w.top.shared.called ?? []).filter(c => c.name === a[0]).map(c => c.input)', name);
// Photographs a dish, as the camera would: larger than it is kept.
const choosePicture = (who, hue) => run(who, `const c = d.createElement("canvas"); c.width = 3000; c.height = 2000; const p = c.getContext("2d");
	const round = (x, y, r, fill) => { p.fillStyle = fill; p.beginPath(); p.arc(x, y, r, 0, 7); p.fill(); };
	p.fillStyle = "#8a6a4f"; p.fillRect(0, 0, 3000, 2000); round(1500, 1000, 900, "#f4efe6"); round(1500, 1000, 680, "hsl(" + a[0] + " 80% 50%)"); for (let i = 0; i < 40; i++) round(1500 + Math.cos(i * 2.4) * i * 15, 1000 + Math.sin(i * 2.4) * i * 15, 40, "hsl(" + (a[0] + i % 5 * 8) + " 70% " + (40 + i % 3 * 12) + "%)");
	return new Promise(done => c.toBlob(done, "image/png")).then(blob => { const files = new w.DataTransfer(); files.items.add(new w.File([blob], "plat.png", { type: "image/png" })); $("#picture-file").files = files.files; $("#picture-file").dispatchEvent(new w.Event("change", { bubbles: true })); })`, hue);
const fillRow = async (who, field, index, values) => { for (const [place, value] of Object.entries(values)) await run(who, 'const e = all(`#${a[0]}-rows > li`)[a[1]].querySelectorAll("input, textarea")[a[2]]; e.value = a[3]; e.dispatchEvent(new w.Event("input", { bubbles: true }))', field, index, Number(place), value); await b.pause(60); };
const names = who => run(who, 'return all("#ingredients-rows > .item-input").map(e => e.querySelectorAll("input")[0].value)');
const isOff = (who, selector) => run(who, 'return $(a[0]).classList.contains("disabled")', selector);
const openRecipe = async (who, hash) => { await click(who, `.page-current a[href="/recipe/${hash}/"]`); await until(who, "$('.page-current #recipe-name')"); await b.pause(400); };
const openToEdit = async who => { await click(who, '.page-current #recipe-edit'); await until(who, "$('#recipe-title')"); await b.pause(400); };
const saveForm = async who => { await click(who, '#recipe-save'); await until(who, "!$('#recipe-form')"); await b.pause(400); };
try {
	for (const who of ['marta', 'joan']) await until(who, "$('.page-current #empty')"); await b.pause(300); await t.shot('empty');

	// A whole recipe: rows, what is wrong in them, order, a photo; tapped twice.
	await click('marta', '#add-button'); await until('marta', "$('#recipe-title')"); await b.pause(300); await t.shot('new'); assert.ok(await isOff('marta', '#recipe-save'), 'nothing to save yet');
	await type('marta', '#recipe-title', 'Arròs de <b>verdures</b> de l’àvia');
	for (const [index, values] of [['Pebrots', '1,5', ''], ['Arròs', '400', 'g'], ['Brou de verdures', '1', 'l']].entries()) { await click('marta', '#add-ingredients'); await fillRow('marta', 'ingredients', index, values); }
	await run('marta', 'const e = all("#ingredients-rows input").at(-1); w.taken = !e.dispatchEvent(new w.KeyboardEvent("keydown", { key: "Enter", bubbles: true, cancelable: true })); return 0'); await b.pause(200); assert.ok(await run('marta', 'return w.taken && all("#ingredients-rows textarea, #ingredients-rows .written-first").length === 4 && all("#ingredients-rows > li")[3].contains(d.activeElement)'), 'Enter goes on to a new row');
	await fillRow('marta', 'ingredients', 3, ['Sal', 'dos', '']); assert.ok(await isOff('marta', '#recipe-save')); assert.match(await text('marta', '#ingredients-rows .item-input-error-message'), /número/); await run('marta', '$("#ingredients-rows").scrollIntoView()'); await b.pause(200); await t.shot('wrong');
	await fillRow('marta', 'ingredients', 3, ['', '', 'un pessic']); assert.match(await text('marta', '#ingredients-rows .item-input-error-message'), /quin ingredient/); await fillRow('marta', 'ingredients', 3, ['Sal', '', 'un pessic']); assert.ok(!(await isOff('marta', '#recipe-save')));
	for (const [index, step] of ['Talla les verdures petites i sofregeix-les a foc lent en una cassola ampla, sense pressa, fins que siguin ben toves.', 'Afegeix-hi l’arròs i remena’l dos minuts.', 'Tira-hi el brou calent i deixa-ho coure divuit minuts.'].entries()) { await click('marta', '#add-steps'); await fillRow('marta', 'steps', index, [step]); }
	await click('marta', '#sort-ingredients'); await b.pause(300); await b.switchFrame(await b.$('#marta')); const [first, third] = [await b.$('#ingredients-rows > li:nth-child(1) .sortable-handler'), await b.$('#ingredients-rows > li:nth-child(3) .sortable-handler')]; await first.scrollIntoView({ block: 'center' }); await b.pause(200);
	await b.action('pointer').move({ origin: first }).down().pause(100).move({ origin: third, duration: 300 }).pause(150).up().perform(); await b.switchFrame(null); await b.pause(500); await t.shot('sorting'); assert.ok(await run('marta', 'return all("#ingredients-rows input").every(e => e.offsetHeight >= 48)')); assert.deepEqual(await names('marta'), ['Arròs', 'Brou de verdures', 'Pebrots', 'Sal']); await click('marta', '#sort-ingredients');
	await run('marta', 'all("#steps-rows .remove-row")[1].click()'); await b.pause(200); assert.equal(await run('marta', 'return all("#steps-rows textarea").length'), 2);
	await choosePicture('marta', 30); await until('marta', "$('#recipe-form .picture img')?.naturalWidth === 1280"); await b.pause(300); await t.shot('form'); await run('marta', '$("#steps-rows").scrollIntoView({ block: "end" })'); await b.pause(300); await t.shot('form-steps');
	await sim('{ fails: m => m === "createOperation" }'); await click('marta', '#recipe-save'); await b.pause(300); assert.equal(await run('marta', 'return $("#recipe-title").value'), 'Arròs de <b>verdures</b> de l’àvia', 'what was typed stays if it fails'); assert.ok(await run('marta', 'return $(".toast.modal-in") !== null')); await sim('{}');
	await run('marta', '$("#recipe-save").click(); $("#recipe-save").click()'); await until('joan', "all('#recipes li').length === 1"); await b.pause(600); assert.equal((await ops('add-recipe')).length, 1, 'one, though tapped twice');
	const [{ hash: rice, payload, blobs }] = await ops('add-recipe'); assert.equal(blobs.length, 1); assert.deepEqual(payload.ingredients.map(({ quantity }) => quantity ?? null), [400, 1, 1.5, null]); assert.equal(payload.steps.length, 2);
	assert.equal(await run('joan', 'return $("#recipes .item-title").textContent'), 'Arròs de <b>verdures</b> de l’àvia');

	// The photo comes after its operation.
	await run('joan', 'w.top.kept = w.top.shared.blobs.get(a[0]); w.top.shared.blobs.delete(a[0])', blobs[0]); await openRecipe('joan', rice); assert.equal(await run('joan', 'return $("#recipe-name ~ .block .picture img").naturalWidth'), 0); await t.shot('without-photo-yet'); await run('joan', 'w.top.shared.blobs.set(a[0], w.top.kept)', blobs[0]); await until('joan', "$('#recipe-name ~ .block .picture img').naturalWidth === 1280");

	// More people, on this screen only.
	for (let i = 0; i < 2; i++) await click('joan', '.page-current .stepper-button-plus'); assert.equal(await text('joan', '.servings'), '6'); assert.match(await text('joan', '#ingredients'), /Arròs ?600 g.*verdures ?1,5 l.*Pebrots ?2,25.*Sal ?un pessic/); assert.equal((await ops('edit-recipe')).length, 0);
	for (let i = 0; i < 7; i++) await run('joan', '$(".page-current .stepper-button-minus").click()').then(() => b.pause(60)); assert.equal(await text('joan', '.servings'), '1', 'never less than one'); for (let i = 0; i < 5; i++) await run('joan', '$(".page-current .stepper-button-plus").click()').then(() => b.pause(60));

	// What there is at home, and what is missing to the shopping list.
	await b.execute(() => (window.answers = { stock: () => ({ items: [{ name: 'arros', quantity: 1, unit: 'kg' }, { name: 'Pebrot', quantity: 1 }, { name: 'Llet', quantity: 1, unit: 'l' }] }) }));
	assert.equal((await called('stock')).length, 0, 'asks only when tapped'); await click('joan', '#ask-at-home'); await until('joan', "$('#at-home-from')"); assert.equal(await text('joan', '#at-home-from'), 'Segons Una altra eina'); assert.match(await text('joan', '#ingredients'), /Arròs ?A casa: 1 kg.*Pebrots ?A casa només: 1/); assert.deepEqual(await run('joan', 'return all("#ingredients .item-media i").map(e => e.getAttribute("aria-label"))'), ['En tens', 'Falta', 'Falta', 'Falta']);
	await b.pause(300); await t.shot('at-home'); await run('joan', '$(".page-current .page-content").scrollTop = 9999'); await b.pause(400); await t.shot('steps');
	await click('joan', '#shop'); await until('joan', "$('#shopping input')"); await b.pause(400); assert.deepEqual(await run('joan', 'return all("#shopping input").map(e => e.checked)'), [false, true, true, true]); await t.shot('shopping');
	await run('joan', 'all("#shopping input")[3].click()'); await b.pause(200); await sim('{ fails: (m, name) => name === "add-tasks" }'); await click('joan', '#shopping-add'); assert.ok(await run('joan', 'return !!$("#shopping") && $(".toast.modal-in").textContent.includes("cap llista")')); await sim('{}');
	await run('joan', '$("#shopping-add").click(); $("#shopping-add").click()'); await until('joan', "!$('#shopping')"); assert.deepEqual(await called('add-tasks'), [{ titles: ['Brou de verdures, 1,5 l', 'Pebrots, 2,25'] }]); await b.pause(500); assert.ok(await run('joan', 'return !!$(".page-current #recipe-name")'), 'still on the recipe');
	await sim('{ fails: (m, name) => name === "stock" }'); await click('joan', '#ask-at-home'); assert.match(await text('joan', '.toast.modal-in'), /No s’ha pogut saber/); await sim('{}');

	// Two change different things at once: both stay, whatever a clock says.
	await openRecipe('marta', rice); await openToEdit('marta'); await openToEdit('joan'); await sim('{ clock: { joan: 365 * 864e5 } }');
	await type('joan', '#recipe-title', 'Arròs de verdures'); await saveForm('joan'); await click('marta', '#recipe-form .stepper-button-plus'); await saveForm('marta'); for (const who of ['marta', 'joan']) await until(who, "$('.page-current #recipe-name').textContent === 'Arròs de verdures'");
	const edits = await ops('edit-recipe'); assert.deepEqual(edits.map(({ payload }) => Object.keys(payload).sort()), [['recipe', 'title'], ['after', 'ingredients', 'recipe', 'servings']]);
	await openToEdit('marta'); await type('marta', '#recipe-title', 'Arròs de l’hort'); await saveForm('marta'); await until('joan', "$('.page-current #recipe-name').textContent === 'Arròs de l’hort'", 'an edit counts after one from a clock ahead'); await sim('{}');
	await openToEdit('marta'); await click('marta', '#recipe-save'); await until('marta', "!$('#recipe-form')"); assert.equal((await ops('edit-recipe')).length, 3, 'nothing changed, nothing written'); await b.pause(400);

	// A file that is no picture is said, and the photo stays; then another one, and none.
	await openToEdit('marta'); await run('marta', 'const files = new w.DataTransfer(); files.items.add(new w.File(["res"], "x.png", { type: "image/png" })); $("#picture-file").files = files.files; $("#picture-file").dispatchEvent(new w.Event("change", { bubbles: true }))'); await until('marta', "$('.toast.modal-in')?.textContent.includes('foto')"); assert.ok(await run('marta', 'return !!$("#recipe-form .picture img")'));
	const pictureShown = () => run('marta', 'return $("#recipe-form .picture img").src'); const before = await pictureShown(); await choosePicture('marta', 110); await b.waitUntil(async () => (await pictureShown()) !== before); await saveForm('marta'); const [{ payload: withPicture, blobs: newBlobs }] = (await ops('edit-recipe')).slice(-1); assert.deepEqual(Object.keys(withPicture).sort(), ['after', 'recipe']); assert.notEqual(newBlobs[0], blobs[0]);
	await openToEdit('marta'); await click('marta', '#picture-remove'); await saveForm('marta'); await until('joan', "!$('.page-current #recipe-name ~ .block .picture')");
	await openToEdit('marta'); await choosePicture('marta', 45); await until('marta', "$('#recipe-form .picture img')?.naturalWidth === 1280"); await saveForm('marta');

	// Leaving with something typed asks first.
	await openToEdit('marta'); await run('marta', '$("#steps-rows").scrollIntoView({ block: "end" })'); await b.pause(300); await t.shot('edit-steps'); assert.ok(await run('marta', 'return all("#steps-rows textarea").every(e => e.scrollHeight <= e.offsetHeight + 1)'), 'each step is read whole'); await run('marta', '$("#recipe-form .page-content").scrollTop = 0'); await type('marta', '#recipe-title', 'Una altra'); await click('marta', '#recipe-cancel'); await t.shot('discard'); await button('marta', 'Continua editant'); assert.ok(await run('marta', 'return !!$("#recipe-form")')); await click('marta', '#recipe-cancel'); await button('marta', 'Descarta'); await until('marta', "!$('#recipe-form')"); await b.pause(400);

	// The list, by title, and searching in it.
	const recipe = (title, servings, ...names) => op('joan', T, 'add-recipe', { title, servings, ingredients: names.map(name => ({ name })), steps: ['Fes-ho.'] });
	const omelette = await recipe('Truita de patates', 4, 'Ous', 'Patates', 'Ceba', 'Oli d’oliva', 'Sal'); await recipe('Crema de carbassa amb llavors torrades i un raig d’oli', 1, 'Carbassa', 'Porro', 'Brou de verdures', 'Llavors de carbassa', 'Nata', 'Pebre negre'); await recipe('Pa amb tomàquet', 2);
	await click('marta', '.page-current .back'); await until('marta', "all('.page-current #recipes li').length === 4"); await b.pause(400); assert.deepEqual(await run('marta', 'return all("#recipes .item-title").map(e => e.textContent.slice(0, 5))'), ['Arròs', 'Crema', 'Pa am', 'Truit']); await t.shot('list');
	await type('marta', '#search', 'TOMAQUET'); await until('marta', "all('#recipes li').length === 1"); await type('marta', '#search', 'ceba'); await until('marta', "$('#recipes .item-title').textContent === 'Truita de patates'"); await t.shot('search'); await type('marta', '#search', 'xocolata'); await until('marta', "$('#not-found')"); await t.shot('not-found'); await type('marta', '#search', ''); await until('marta', "all('#recipes li').length === 4");
	if (theme === 'ios') { await run('marta', 'const c = $(".page-current .page-content"); c.style.paddingBottom = "500px"; c.scrollTop = 120'); await until('marta', "$('.page-current .navbar').classList.contains('navbar-large-collapsed')"); }

	// Removed while someone edits it, and while someone chooses what to buy.
	await openRecipe('marta', omelette); await openToEdit('marta'); await type('marta', '#recipe-title', 'Truita'); await goTo('joan', `&route=/recipe/${omelette}/`); await until('joan', "$('.page-current #recipe-name')"); await b.pause(500); await click('joan', '.page-current #shop'); await until('joan', "$('#shopping input')"); assert.ok(await run('joan', 'return all("#shopping input").every(e => e.checked)')); await b.pause(400); await click('joan', '#shopping-cancel'); await until('joan', "!$('#shopping')"); await b.pause(400);
	await click('joan', '.page-current #recipe-remove'); await t.shot('remove'); await button('joan', 'Esborra'); await until('joan', "$('.page-current #recipes')"); await click('marta', '#recipe-save'); await until('marta', "$('.toast.modal-in')?.textContent.includes('esborrat')"); await click('marta', '#recipe-cancel'); await button('marta', 'Descarta'); await until('marta', "$('.page-current #removed')"); await b.pause(400); await t.shot('removed');
	await sim('{ delay: 150 }'); for (const screen of ['edit', 'shopping']) { await goTo('joan', `&route=/recipe/${omelette}/${screen}/`); await until('joan', "$('.popup #removed')"); } await sim('{}');

	// Only looking.
	await goTo('joan', '&readOnly=1'); await until('joan', "w.location.search.includes('readOnly') && $('#recipes li')"); await openRecipe('joan', rice); assert.ok(await run('joan', 'return !$(".page-current #recipe-edit") && !$("#shop") && !$("#ask-at-home")')); await click('joan', '.page-current .stepper-button-plus'); assert.equal(await text('joan', '.servings'), '6'); await t.shot('read-only');
	assert.deepEqual(await t.errors(), []); console.log('recipes', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('recipes', theme, 'FAILED', e.stack.slice(0, 700), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

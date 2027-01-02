import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('calendar', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op } = t; const T = 'events/';
try {
	for (const who of ['marta', 'joan']) await until(who, "$('#month .calendar-day')"); await b.pause(500);
	const day = await run('marta', 'return new Date().toLocaleDateString("sv")'); await click('marta', '#add-button'); await until('marta', "$('#event-title')"); assert.equal(await run('marta', 'return $("#event-day").value'), day);
	await type('marta', '#event-title', 'Sopar <b>a casa</b>'); await type('marta', '#event-start', '21:00'); await type('marta', '#event-end', '20:00'); await b.pause(200); assert.ok(await run('marta', 'return $("#event-save").classList.contains("disabled") && $(".item-input-error-message").offsetHeight > 0'), 'says the end is wrong'); await t.shot('form');
	await type('marta', '#event-end', '23:00'); await b.pause(150); await run('marta', '$("#event-save").click(); $("#event-save").click()'); await until('joan', "all('#events a').length === 1 && $('#events').textContent.includes('21:00 – 23:00')"); await b.pause(600); assert.equal(await run('marta', 'return all("#events a").length'), 1);
	assert.ok(await run('joan', 'return $("#month .calendar-day-has-events") !== null'), 'the day is marked');
	const event = await run('marta', 'return w.top.shared.ops.get("events/")[0].hash');
	// Both open it; each changes something else; both changes stay.
	await click('marta', '#events a'); await until('marta', "$('#event-name')?.textContent === 'Sopar <b>a casa</b>' && $('#event-times').textContent === '21:00 – 23:00'"); await b.pause(400); await t.shot('details'); await click('marta', '.page-current .back'); await b.pause(500);
	const openToEdit = async who => { await click(who, '#events a'); await until(who, "$('.page-current #event-edit')"); await b.pause(400); await click(who, '.page-current #event-edit'); await until(who, "$('#event-title')"); };
	const backToMonth = async who => { await until(who, "!$('#event-popup')"); await click(who, '.page-current .back'); await until(who, "$('.page-current #month')"); await b.pause(400); };
	for (const who of ['marta', 'joan']) await openToEdit(who);
	await type('joan', '#event-start', '20:30'); await click('joan', '#event-save'); await type('marta', '#event-title', 'Sopar'); await click('marta', '#event-save'); await until('joan', "$('#event-name').textContent === 'Sopar'", 'the page follows what the other changes'); for (const who of ['marta', 'joan']) await backToMonth(who);
	for (const who of ['marta', 'joan']) await until(who, "/Sopar\\s*20:30 – 23:00/.test($('#events').textContent)", 'both edits');
	await openToEdit('marta'); await type('marta', '#event-end', ''); await click('marta', '#event-save'); await backToMonth('marta'); assert.doesNotMatch(await run('marta', 'return $("#events").textContent'), /23:00/);
	await until('marta', "$('#events').textContent.includes('Canelons')"); await b.pause(300); await t.shot('month');
	// iOS's large title goes as the page scrolls.
	if (theme === 'ios') { await run('marta', 'const c = $(".page-current .page-content"); c.style.paddingBottom = "400px"; c.scrollTop = 90'); await until('marta', "$('.page-current .navbar').classList.contains('navbar-large-collapsed')"); await run('marta', '$(".page-current .page-content").scrollTop = 0; $(".page-current .page-content").style.paddingBottom = ""'); await b.pause(300); }
	const title = () => run('marta', 'return $("#month-title").textContent'); const first = await title(); await click('marta', '#next'); await b.pause(500); assert.notEqual(await title(), first); await click('marta', '#today'); await b.pause(700); assert.equal(await title(), first); assert.ok((await run('marta', 'return $("#events").textContent')).includes('Sopar'));
	const picked = await run('marta', 'const e = all("#month .calendar-month-current .calendar-day:not(.calendar-day-prev):not(.calendar-day-next)").find(e => Number(e.dataset.day) === 3); e.click(); return true'); await b.pause(200); assert.ok(await run('marta', 'return $("#picked-day").textContent.includes("3 de") && !!$("#empty")'));
	await openToEdit('joan'); await sim('{ delay: 900 }'); await type('joan', '#event-title', 'lent'); await run('joan', '$("#event-save").click()'); await click('joan', '#event-cancel'); await button('joan', 'Descarta'); await b.pause(1500); assert.ok(await run('joan', 'return !!$(".page-current[data-name=event]")'), 'still on the event'); await sim('{}');
	await click('joan', '.page-current #event-remove'); await button('joan', 'Esborra'); await until('joan', "$('.page-current #month') && all('#events a').length === 0");
	await sim('{ delay: 150 }'); await run('joan', 'w.location.href = "/calendar/?as=joan&theme=" + a[0] + "&route=/event/" + a[1] + "/edit/"', theme, event); await until('joan', "$('#event-popup #removed')"); await sim('{}');
	await run('joan', 'w.location.href = "/calendar/?as=joan&theme=" + a[0] + "&route=/event/" + a[1] + "/"', theme, event); await until('joan', "$('.page-current #removed')");
	await b.pause(300); assert.deepEqual(await t.errors(), []); console.log('calendar', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('calendar', theme, 'FAILED', e.message.slice(0, 400), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

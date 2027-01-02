import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('quiz', theme, { dark: !!dark }); const { b, run, until, click, type, button, sim, op, allow, writeName } = t; const T = 'quizzes/';
const ops = kind => run('marta', 'return (w.top.shared.ops.get("quizzes/") ?? []).filter(o => o.type === a[0])', kind);
const text = (who, selector) => run(who, 'return $(a[0])?.textContent.replace(/\\s+/g, " ").trim() ?? null', `.page-current ${selector}`);
const goTo = (who, query = '') => run(who, 'w.location.href = "/quiz/?as=" + who + "&theme=" + a[0] + a[1]', theme, query);
const long = (who, expr) => b.waitUntil(() => run(who, `return !!(${expr})`), { timeout: 20000, interval: 80, timeoutMsg: `${theme} ${who}: ${expr}` });
const isOff = (who, selector) => run(who, 'return $(a[0]).classList.contains("disabled")', selector);
const isAt = (who, start) => long(who, `$('.page-current #status')?.textContent.startsWith('${start}')`);
const asks = (who, question) => until(who, `$('.page-current .question #question-text')?.textContent === '${question}'`);
const answer = (who, index) => run(who, 'all(".page-current .answer")[a[0]].click()', index);
const goOn = () => run('marta', '$(".page-current #go-on").click(); $(".page-current #go-on")?.click()');
const fillQuestion = async (index, { text, answers, right, seconds }) => {
	const at = selector => `all(".question-fields")[${index}].querySelectorAll("${selector}")`;
	const write = (selector, place, value) => run('marta', `const e = ${at(selector)}[a[0]]; e.value = a[1]; e.dispatchEvent(new w.Event("input", { bubbles: true })); e.dispatchEvent(new w.Event("change", { bubbles: true }))`, place, value);
	await write('textarea', 0, text); for (const [place, value] of answers.entries()) await write('textarea', place + 1, value);
	if (right !== undefined) await run('marta', `${at('.right-mark input')}[a[0]].click()`, right); if (seconds) await write('select', 0, seconds); await b.pause(150);
};
const missing = () => run('marta', 'return all(".missing").map(e => e.textContent)');
const CAPITAL = 'Quina és la capital d’Eslovènia?', LONG = 'Quin d’aquests rius neix al Pirineu, travessa la plana i arriba al mar just al costat de Sant Pere Pescador?', PLANET = 'Quin planeta és el més gros?', YEAR = 'Quants dies té un any de traspàs?';
try {
	for (const who of ['marta', 'joan']) await until(who, "$('.page-current #empty')"); await b.pause(300); await t.shot('empty'); assert.ok(!(await run('marta', 'return $("#permission")')), 'only looking asks nothing');

	// ---- Writing one: what is missing is said, and what fails stays ----
	await click('marta', '#add-button'); await until('marta', "$('#quiz-title')"); await b.pause(300); await t.shot('form-new'); assert.ok(await isOff('marta', '#quiz-save'));
	await type('marta', '#quiz-title', 'Una mica <b>de tot</b>');
	await fillQuestion(0, { text: '', answers: ['Zagreb'] }); assert.deepEqual(await missing(), ['Falta escriure la pregunta.']); await fillQuestion(0, { text: CAPITAL, answers: ['Zagreb'] }); assert.deepEqual(await missing(), ['Calen dues respostes com a mínim.']);
	await fillQuestion(0, { text: CAPITAL, answers: ['Zagreb', 'Zagreb'] }); assert.deepEqual(await missing(), ['Hi ha dues respostes iguals.']); await fillQuestion(0, { text: CAPITAL, answers: ['Zagreb', 'Ljubljana', 'Bratislava', 'Sarajevo'] }); assert.deepEqual(await missing(), ['Marca quina és la resposta bona.']); assert.ok(await isOff('marta', '#quiz-save')); await b.pause(200); await t.shot('form-missing');
	await fillQuestion(0, { text: CAPITAL, answers: [], right: 1, seconds: 30 }); assert.deepEqual(await missing(), []); assert.ok(!(await isOff('marta', '#quiz-save')));
	for (const [index, question] of [{ text: LONG, answers: ['El Llobregat, que passa per Martorell i el Prat', '', 'El Fluvià', 'La Tordera'], right: 2, seconds: 20 }, { text: 'Aquesta la trauré', answers: ['Sí'] }, { text: PLANET, answers: ['Saturn', 'Júpiter'], right: 1, seconds: 10 }, { text: YEAR, answers: ['364', '365', '366'], right: 2, seconds: 10 }].entries()) { await click('marta', '#add-question'); await fillQuestion(index + 1, question); }
	await run('marta', 'all(".remove-question")[2].click()'); await b.pause(500); await button('marta', 'Treu'); assert.equal(await run('marta', 'return all(".question-fields").length'), 4); assert.equal(await run('marta', 'return all(".question-fields")[2].querySelector("textarea").value'), PLANET, 'the one taken out is that one');
	await click('marta', '#add-question'); assert.ok(!(await isOff('marta', '#quiz-save')), 'one left empty is none'); await run('marta', '$("#quiz-form .page-content").scrollTop = 420'); await b.pause(400); await t.shot('form');
	await sim('{ fails: m => m === "createOperation" }'); await click('marta', '#quiz-save'); await allow('marta'); await b.pause(400); assert.ok(await run('marta', 'return !!$("#quiz-title") && !!$(".toast.modal-in")')); await sim('{}'); await click('marta', '#quiz-cancel'); await button('marta', 'Continua editant');
	await run('marta', '$("#quiz-save").click(); $("#quiz-save").click()'); await until('joan', "all('#quizzes li').length === 1"); await b.pause(600); const [{ hash: quiz, payload }] = await ops('add-quiz'); assert.equal((await ops('add-quiz')).length, 1, 'one, though tapped twice');
	assert.deepEqual(payload.questions.map(({ answers, right, seconds }) => [answers.length, right, seconds]), [[4, 1, 30], [3, 1, 20], [2, 1, 10], [3, 2, 10]], 'the right one is still that one without the empty one before it');
	await op('joan', T, 'add-quiz', { title: 'Plats d’aquí', questions: [{ text: 'Què no porta mai l’escalivada?', answers: ['Pebrot', 'Patata fregida'], right: 1, seconds: 20 }] }); await until('marta', "all('#quizzes li').length === 2"); await b.pause(200); await t.shot('list');

	// ---- Its page: who did not write it does not read the questions ----
	await click('joan', `.page-current a[href="/quiz/${quiz}/"]`); await click('marta', `.page-current a[href="/quiz/${quiz}/"]`); await b.pause(400); await t.shot('quiz'); assert.ok(await run('joan', 'return !$(".page-current #questions") && !$(".page-current #quiz-edit") && !$(".page-current #quiz-remove")')); assert.match(await text('marta', '#questions'), /Eslovènia\? ?Ljubljana/);
	await click('marta', '#quiz-edit'); await until('marta', "$('#quiz-title')"); await b.pause(300); assert.equal(await run('marta', 'return all(".question-fields")[1].querySelectorAll(".right-mark input")[1].checked'), true); await type('marta', '#quiz-title', 'Una mica de tot'); await click('marta', '#quiz-save'); await until('joan', "$('.page-current #quiz-name').textContent === 'Una mica de tot'"); assert.deepEqual((await ops('edit-quiz')).map(({ payload }) => Object.keys(payload).sort()), [['quiz', 'title']]); await b.pause(500);

	// ---- The invitation: it goes with the game, and no is told once ----
	await run('joan', '$(".page-current .back").click()'); await run('marta', '$(".page-current #quiz-start").click(); $(".page-current #quiz-start").click()'); await until('joan', "$('.dialog.modal-in')"); await b.pause(400); await t.shot('invited'); assert.ok(await isOff('marta', '.page-current #go-on'), 'nobody to ask yet');
	await click('marta', '#game-leave'); await until('joan', "!$('.dialog.modal-in') && !$('#games')", 'both go'); await b.pause(500); await click('marta', '.page-current #quiz-start'); await until('joan', "$('.dialog.modal-in')"); await b.pause(400); await button('joan', 'Ara no'); await b.pause(1300); assert.ok(!(await run('joan', 'return $(".dialog.modal-in")'))); await t.shot('live-in-list');
	await click('joan', '#games a'); await writeName('joan', 'Joan "Nano" <b>'); await until('marta', "$('.page-current #players')?.textContent.includes('Joan \"Nano\" <b>')"); await b.pause(500); await t.shot('lobby');

	// ---- A question on both at once, with a clock a year ahead; the first answer counts ----
	await sim('{ clock: { joan: 365 * 864e5, marta: -864e5 } }'); await goOn(); for (const who of ['marta', 'joan']) await asks(who, CAPITAL); await b.pause(500);
	const seconds = who => run(who, 'return Number($(".page-current #seconds-left").textContent)'); assert.ok(Math.abs((await seconds('marta')) - (await seconds('joan'))) <= 1 && (await seconds('joan')) >= 27); assert.ok(await run('joan', 'return all(".page-current .answer").every(e => e.offsetHeight >= 48)')); await t.shot('question');
	const game = await run('joan', 'return w.shownRoute.split("/")[2]'); const lie = (who, kind, payload) => run(who, 'return w.eval("import(\'./__api.js\')").then(api => api.sendEphemeral("quizzes/", a[0], a[1]))', kind, payload);
	await lie('joan', 'game', { game, sequence: 1e6, title: 'fals', phase: 'stopped', questionCount: 1 }); await b.pause(300); await asks('marta', CAPITAL);
	await run('joan', 'const [, right, , wrong] = all(".page-current .answer"); wrong.click(); right.click()'); await isAt('joan', 'No era aquesta'); assert.ok(await run('marta', 'return !!$(".page-current .answer-chosen")'), 'all have answered: it ends'); await b.pause(300); await t.shot('results-wrong');
	assert.deepEqual(await run('marta', 'return all(".page-current .answer-chosen").map(e => e.textContent.replace(/\\D/g, ""))'), ['0', '0', '0', '1']);

	// ---- Someone comes in late, and measures from when it was asked ----
	await b.execute(theme => { const frame = document.createElement('iframe'); frame.id = 'laia'; frame.style.cssText = 'position:fixed;left:0;top:0;opacity:0;pointer-events:none'; frame.src = `/quiz/?theme=${theme}&as=laia`; document.body.append(frame); }, theme); await until('laia', "$('.dialog.modal-in')", 'invited on opening');
	await goOn(); await asks('joan', LONG); await b.pause(2800); await t.shot('question-long');
	await button('laia', 'Juga'); await writeName('laia', 'Laia'); await asks('laia', LONG); assert.ok(Math.abs((await seconds('laia')) - (await seconds('marta'))) <= 1, 'as many seconds as the others'); await until('laia', "!all('.page-current .answer')[1].disabled"); await answer('joan', 0); await isAt('joan', 'Resposta enviada'); await until('marta', "$('.page-current #status').textContent === '1 de 2 han respost'"); await b.pause(300); await t.shot('answered'); await answer('laia', 1); await isAt('laia', 'Correcte! +'); await isAt('joan', 'No era aquesta'); await b.pause(300); await t.shot('results');
	const pointsOf = async name => Number((await run('marta', 'return all(".page-current #players li").find(e => e.textContent.includes(a[0])).querySelector(".item-after").textContent', name)).replace(/\D/g, '')); const laias = await pointsOf('Laia'); assert.ok(laias >= 500 && laias < 960, `half at least, and less for being late: ${laias}`); assert.equal(await pointsOf('Joan'), 0);

	// ---- Someone leaves: nobody waits for them; back in, their points are there ----
	await goOn(); await asks('laia', PLANET); await click('laia', '#game-leave'); await asks('joan', PLANET); await answer('joan', 1); await isAt('joan', 'Correcte'); await until('laia', "$('.page-current #games')"); assert.equal(await pointsOf('Laia'), laias); await click('laia', '#games a'); await until('laia', "$('.page-current #players')"); await b.pause(1300);

	// ---- The host is not heard for a while, and comes back; the time runs out ----
	await sim('{ fails: (m, _t, kind) => m === "sendEphemeral" && kind === "game" }'); await long('joan', "$('.page-current #host-silent')"); await t.shot('host-silent'); await sim('{}'); await until('joan', "!$('.page-current #host-silent')");
	await goOn(); await asks('joan', YEAR); await asks('laia', YEAR); await isAt('joan', 'S’ha acabat el temps'); await isAt('joan', 'No has respost a temps'); await b.pause(300); await t.shot('results-last'); assert.equal(await text('marta', '#go-on'), 'Mostra el podi');

	// ---- The podium, whose result could not be saved at first ----
	await sim('{ fails: m => m === "createOperation" }'); await goOn(); await until('marta', "$('.page-current #save-result')"); await b.pause(300); await t.shot('unsaved'); await sim('{}'); await run('marta', '$(".page-current #save-result").click(); $(".page-current #save-result")?.click()'); await until('marta', "!$('.page-current #save-result')"); await b.pause(400);
	const results = await ops('add-result'); assert.equal(results.length, 1, 'once'); assert.deepEqual(results[0].payload.scores.map(({ player }) => player).sort(), ['joan', 'laia']); assert.match(await text('laia', '#status'), /Has guanyat|Has quedat 2n/); await b.pause(3000); await long('joan', "!$('.toast.modal-in') && !w.parent.document.getElementById('marta').contentDocument.querySelector('.toast.modal-in')"); await t.shot('podium');
	await assert.rejects(op('joan', T, 'add-result', { quiz, scores: [{ player: 'joan', points: 50000 }] }), 'nobody gives themselves points');
	await click('marta', '#game-leave'); await until('marta', "$('.page-current #results')"); await b.pause(4500); assert.ok(await run('joan', 'return !!$(".page-current #podium")'), 'the podium stays for who looks at it'); await run('joan', '$(".page-current #game-leave").click()'); await click('joan', `.page-current a[href="/quiz/${quiz}/"]`); await b.pause(400); await t.shot('quiz-results');

	// ---- The host stops it halfway, and asks first ----
	await click('marta', '#quiz-start'); await until('joan', "$('.dialog.modal-in')"); await b.pause(300); await button('joan', 'Juga'); await until('marta', "$('.page-current #players')"); await goOn(); await asks('joan', CAPITAL); await click('marta', '#game-leave'); await t.shot('stop'); await button('marta', 'Acaba'); await until('joan', "$('.page-current #ended')"); await b.pause(400); await t.shot('ended'); assert.equal((await ops('add-result')).length, 1); await until('marta', "$('.page-current #quiz-name')");

	// ---- Twelve people ----
	const crowd = ['Pere', 'Núria', 'Oriol', 'Mercè', 'Arnau', 'Montserrat Puigdomènech', 'Biel', 'Júlia', 'Pau', 'Ona']; for (const [index, name] of crowd.entries()) await run('marta', 'const add = (topic, type, payload, author) => { w.top.shared.ops.get(topic).push({ author, type, payload, blobs: [], rules: "rules", hash: author + type, timestamp: Date.now() * 1000, logId: author, position: 0 }); w.top.shared.newOps.forEach(tell => tell({ topicId: topic, logId: author, author, length: 1 })); }; add("profiles/", "set-profile", { name: a[1] }, "p" + a[0])', index, name);
	await b.pause(500); await click('marta', '.page-current #quiz-start'); await until('joan', "$('#ended') && $('.page-current')"); const second = await run('marta', 'return w.shownRoute.split("/")[2]'); for (const index of crowd.keys()) await run('marta', 'w.top.shared.heard.forEach(hear => hear({ topicId: "quizzes/", author: "p" + a[0], type: "playing", payload: { game: a[1] } }))', index, second); await until('marta', "all('.page-current #players li').length === 10"); await t.shot('lobby-crowd');
	for (let number = 1; number <= 4; number++) { await run('marta', '$(".page-current #go-on").click()'); await until('marta', "$('.page-current .question')"); for (const index of crowd.keys()) await run('marta', 'w.top.shared.heard.forEach(hear => hear({ topicId: "quizzes/", author: "p" + a[0], type: "playing", payload: { game: a[1], answered: { question: a[2], answer: (a[0] + a[2]) % 4 < 2 ? 1 : 0, elapsed: a[0] * 700 } } }))', index, second, number); await until('marta', "$('.page-current #go-on')"); }
	await t.shot('results-crowd'); await run('marta', '$(".page-current #go-on").click()'); await until('marta', "$('.page-current #podium')"); await b.pause(500); await t.shot('podium-crowd'); await click('marta', '#game-leave'); await b.pause(300); await t.shot('quiz-crowd');

	// ---- Removed, someone else's, and only looking ----
	await goTo('joan', `&route=/quiz/${quiz}/edit/`); await until('joan', "$('#cannot-edit')"); await b.pause(400); await t.shot('cannot-edit'); await goTo('joan', '&route=/game/noexisteix/'); await long('joan', "$('.page-current #ended')"); await goTo('joan', `&route=/quiz/${quiz}/`); await until('joan', "$('.page-current #quiz-name')");
	await run('marta', '$(".page-current #quiz-remove").click()'); await b.pause(500); await t.shot('remove'); await button('marta', 'Esborra'); await until('marta', "$('.page-current #quizzes')"); await until('joan', "$('.page-current #removed')");
	const left = await run('marta', 'return $(".page-current #quizzes a").getAttribute("href")'); await run('joan', 'w.location.href = "/quiz/?readOnly=1&theme=" + a[0] + "&route=" + a[1]', theme, left); await until('joan', "w.location.search.includes('readOnly') && $('.page-current #quiz-start')"); await b.pause(400); await t.shot('read-only'); await click('joan', '.page-current #quiz-start'); assert.ok(await run('joan', 'return w.top.shared.offers > 0 && !$(".toast.modal-in") && !!$(".page-current #quiz-name")'));
	await run('joan', 'w.location.href = "/quiz/?readOnly=1&theme=" + a[0] + "&route=/game/abc/"', theme); await until('joan', "$('.page-current #only-looking')");
	assert.deepEqual(await t.errors(), []); console.log('quiz', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('quiz', theme, 'FAILED', e.stack.slice(0, 700), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

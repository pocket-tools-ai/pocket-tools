import assert from 'node:assert/strict'; import { open } from './drive.mjs';
const [theme, dark] = process.argv.slice(2); const t = await open('documents', theme, { dark: !!dark }); const { b, ask, run, until, click, type, button, sim, op, allow, writeName } = t;
const keys = { Enter: 13, Backspace: 8, z: 90, b: 66 }; const CTRL = 2;
/** Real keys, in whichever of the two pages has the focus. */
const press = async (key, modifiers = 0) => { const event = { key, code: key, windowsVirtualKeyCode: keys[key], modifiers, ...(key === 'Enter' && { text: '\r' }) }; await b.sendCommand('Input.dispatchKeyEvent', { type: 'keyDown', ...event }); await b.sendCommand('Input.dispatchKeyEvent', { type: 'keyUp', ...event }); await b.pause(40); };
const write = async text => { for (const [i, line] of text.split('\n').entries()) { if (i) await press('Enter'); for (const letter of line) await b.sendCommand('Input.insertText', { text: letter }); } await b.pause(40); };
/** Puts the caret after `text`, or selects it. */
const caret = (who, text, select = false) => run(who, `w.focus(); $('#text').focus(); const walker = d.createTreeWalker($('#text'), 4); let node; while ((node = walker.nextNode()) && !node.data.includes(a[0])); const from = node.data.indexOf(a[0]); d.getSelection().setBaseAndExtent(node, a[1] ? from : from + a[0].length, node, from + a[0].length)`, text, select).then(() => b.pause(60));
const caretAtEnd = who => run(who, `w.focus(); $('#text').focus(); d.getSelection().selectAllChildren($('#text').lastChild); d.getSelection().collapseToEnd()`).then(() => b.pause(60));
/** Without taking the focus from the other one: in a browser only one page has it. */
const writeMeanwhile = (who, after, text) => run(who, `const walker = d.createTreeWalker($("#text"), 4); let node; while ((node = walker.nextNode()) && !node.data.includes(a[0])); d.getSelection().collapse(node, node.data.indexOf(a[0]) + a[0].length); d.execCommand("insertText", false, a[1])`, after, text).then(() => b.pause(60));
const textOf = who => run(who, 'return [...$("#text").children].map(line => (line.dataset.line ? `[${line.dataset.line}] ` : "") + line.innerHTML.replace("<br>", "")).join("\\n")');
const both = async expected => { for (const who of ['marta', 'joan']) await b.waitUntil(async () => (await textOf(who)) === expected, { timeout: 5000, interval: 80, timeoutMsg: `${who} has not ${JSON.stringify(expected)}` }).catch(async e => { throw new Error(`${e.message} but ${JSON.stringify(await textOf(who))}`); }); };
/** A phone's keyboard, that shows a word before it is decided. */
const compose = text => b.sendCommand('Input.imeSetComposition', { text, selectionStart: text.length, selectionEnd: text.length });
const paste = (who, text) => run(who, 'const data = new w.DataTransfer(); data.setData("text/plain", a[0]); data.setData("text/html", "<h1>no</h1>"); $("#text").dispatchEvent(new w.ClipboardEvent("paste", { clipboardData: data, bubbles: true, cancelable: true }))', text).then(() => b.pause(60));
const reopen = async (who, query = '') => { await run(who, 'w.location.href = "/documents/?as=" + who + "&theme=" + a[0] + a[1]', theme, query); await b.pause(300); };
const opsOf = (topicId, type) => run('marta', 'return (w.top.shared.ops.get(a[0]) ?? []).filter(o => o.type === a[1]).map(o => ({ author: o.author, payload: o.payload, blobs: o.blobs.length, hash: o.hash }))', topicId, type);
try {
	await until('marta', "$('#empty')"); await until('joan', "$('#empty')"); await t.shot('empty');
	await run('marta', '$("#add-button").click(); $("#add-button").click()'); await allow('marta'); await until('marta', "$('#text')"); await b.pause(600); assert.equal((await opsOf('documents/', 'add-document')).length, 1, 'one, though tapped twice');
	const document = (await opsOf('documents/', 'add-document'))[0].hash; const D = `document/${document}`;
	assert.equal(await run('marta', 'return d.activeElement.id'), 'title'); await t.shot('new');
	await run('marta', 'w.focus(); $("#title").focus()'); await write('Acta de la reunió'); await press('Enter'); assert.equal(await run('marta', 'return d.activeElement.id'), 'text');
	await write('Hem quedat dissabte.\nPortar\ncadires\ntaules');
	await until('joan', "$('#documents')?.textContent.includes('Acta de la reunió')"); await click('joan', '#documents a'); await until('joan', "$('#text')"); await both('Hem quedat dissabte.\nPortar\ncadires\ntaules');
	await b.pause(500); await t.shot('text');
	await caret('marta', 'dissabte', true); await click('marta', '#bold');
	await caret('marta', 'Portar'); await click('marta', '#heading'); await caret('marta', 'cadires'); await click('marta', '#todo'); await caret('marta', 'taules'); await click('marta', '#todo');
	await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[todo] cadires\n[todo] taules\n'); await t.shot('formats');
	// What is done in the page is what other devices have, and a format is taken away as it was put.
	await caret('marta', 'cadires'); await run('marta', 'const line = [...$("#text").children][2]; line.dispatchEvent(new w.MouseEvent("click", { bubbles: true, clientX: line.getBoundingClientRect().left + 10 }))'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[done] cadires\n[todo] taules\n');
	// Enter goes on with a list, unticked, and ends it on an item with nothing.
	await caret('marta', 'cadires'); await press('Enter'); await write('gots\n'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[done] cadires\n[todo] gots\n[todo] \n[todo] taules\n'); await press('Enter'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[done] cadires\n[todo] gots\n\n[todo] taules\n');
	await press('Backspace'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[done] cadires\n[todo] gots\n[todo] taules\n');
	// Backspace where a line starts first makes it a plain one.
	await run('marta', 'd.getSelection().collapse([...$("#text").children][4].firstChild, 0)'); await press('Backspace'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[done] cadires\n[todo] gots\ntaules\n');
	await caret('marta', 'Portar'); await press('Enter'); await write('coses'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\ncoses\n[done] cadires\n[todo] gots\ntaules\n');
	// Bold chosen before writing.
	await caretAtEnd('marta'); await click('marta', '#bold'); assert.equal(await run('marta', 'return $("#bold").getAttribute("aria-pressed")'), 'true'); await write('Molt'); await click('marta', '#bold'); await write(' bé'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\ncoses\n[done] cadires\n[todo] gots\ntaules\n<b>Molt</b> bé');
	await caret('marta', 'coses', true); await click('marta', '#bullet'); await click('marta', '#italic'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\n[bullet] <i>coses</i>\n[done] cadires\n[todo] gots\ntaules\n<b>Molt</b> bé'); await b.pause(700); await t.shot('all-formats'); await click('marta', '#bullet'); await click('marta', '#italic'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\ncoses\n[done] cadires\n[todo] gots\ntaules\n<b>Molt</b> bé');

	// Two people in the same paragraph, letter by letter.
	const before = 'Hem quedat <b>dissabte</b>.\n[heading] Portar\ncoses\n[done] cadires\n[todo] gots\ntaules\n<b>Molt</b> bé';
	await caret('joan', 'taules'); await allow('joan'); await caret('joan', 'taules'); await caret('marta', 'coses');
	for (const [i, letter] of [...'!!!!'].entries()) { await caret('marta', 'coses' + '!'.repeat(i)); await write(letter); await caret('joan', 'taules' + '?'.repeat(i)); await write('?'); }
	await both(before.replace('coses', 'coses!!!!').replace('taules', 'taules????'));
	await caret('marta', 'quedat'); await write(' molt'); await writeMeanwhile('joan', 'Hem', ' ja'); await both('Hem ja quedat molt <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé');
	assert.equal(await run('marta', 'const s = d.getSelection(); return s.anchorNode.data.slice(0, s.anchorOffset)'), 'Hem ja quedat molt', 'the caret stays where it was written');
	await until('joan', "$('.caret')?.textContent === 'Marta Puig'"); assert.ok(!(await run('marta', 'return $(".caret")')), 'who is elsewhere has none'); await t.shot('carets');
	// Each undoes only what is theirs, though the other wrote after.
	await run('joan', '$("#undo").click()'); await both('Hem quedat molt <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé');
	await click('marta', '#undo'); await both('Hem quedat <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé'); await press('z', CTRL + 8); await both('Hem quedat molt <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé'); await click('marta', '#undo');

	// A word being composed is not touched by what others write, which comes in after it.
	await caretAtEnd('marta'); await run('marta', 'w.word = $("#text").lastChild'); await compose(' n'); await compose(' nò'); await op('joan', D, 'sum-up', { text: '', edits: 1 }); await writeMeanwhile('joan', 'Hem', ' ja'); await b.pause(500);
	assert.ok((await textOf('marta')).startsWith('Hem quedat'), 'it waits'); await compose(' nòria'); assert.ok(await run('marta', 'return w.word === $("#text").lastChild')); await b.sendCommand('Input.insertText', { text: ' nòria' });
	await both('Hem ja quedat <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé nòria');

	// Pasted, only the text, in one step to undo. Emojis that share half of what they are.
	await caret('marta', 'nòria', true); await paste('marta', 'pont 😀\r\n<b>vell</b>'); await both('Hem ja quedat <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé pont 😀\n&lt;b&gt;vell&lt;/b&gt;');
	await caret('marta', '😀', true); await b.sendCommand('Input.insertText', { text: '😁' }); await write('!'); await both('Hem ja quedat <b>dissabte</b>.\n[heading] Portar\ncoses!!!!\n[done] cadires\n[todo] gots\ntaules????\n<b>Molt</b> bé pont 😁!\n&lt;b&gt;vell&lt;/b&gt;');
	// All of it deleted, and back.
	await run('marta', 'd.getSelection().selectAllChildren($("#text"))'); await press('Backspace'); await b.pause(200); await both(''); await write('Torna-hi'); await both('Torna-hi'); await press('z', CTRL); await press('z', CTRL); await b.pause(200); await t.shot('undone'); assert.ok((await textOf('marta')).startsWith('Hem ja quedat <b>'));

	// Without a connection each goes on, what is written is said not to be saved, and once there is one it is all there, though who wrote it has left.
	await run('marta', 'd.getSelection().selectAllChildren($("#text"))'); await press('Backspace'); await write('Un dos tres'); await both('Un dos tres'); await b.pause(1300);
	await sim('{ fails: m => m === "createOperation" || m === "sendEphemeral" }'); await caret('marta', 'dos', true); await write('2'); await writeMeanwhile('joan', 'dos', ' i mig'); await writeMeanwhile('joan', 'Un', ' (1)'); await until('marta', "$('.toast.modal-in')?.textContent.includes('No s’ha pogut desar')"); await b.pause(400); await t.shot('not-saved');
	assert.equal(await textOf('joan'), 'Un (1) dos i mig tres'); await click('marta', '.page-current .back'); await until('marta', "$('.page-current #documents')"); await sim('{}');
	await b.waitUntil(async () => (await textOf('joan')).includes('2'), { timeout: 9000, timeoutMsg: 'what was written without a connection is lost' }); assert.equal(await textOf('joan'), 'Un (1) 2 i mig tres');
	await b.waitUntil(() => run('marta', 'return $("#documents").textContent.includes("Un (1)")'), { timeout: 17000, timeoutMsg: 'the list does not say how it begins' }); await click('marta', '#documents a'); await until('marta', "$('#text')"); await both('Un (1) 2 i mig tres'); await b.pause(400);

	// What is no text of ours is left out, from an operation and from a message, and nothing breaks.
	await op('joan', D, 'change', { update: 'AAAA' }); await run('joan', 'return w.eval("import(\'./__api.js\')").then(api => Promise.all([{ update: "AAAA", caret: "AAAA" }, { update: "A", caret: "A" }, { caret: "" }].map(message => api.sendEphemeral(a[0], "typing", message)))).then(() => 0)', D);
	const strange = await run('joan', `return w.eval("import('./lib/loro/index.js')").then(({ LoroDoc }) => { const doc = new LoroDoc(); doc.configTextStyle({ line: { expand: 'none' }, bold: { expand: 'after' } }); const text = doc.getText('body'); text.insert(0, '<img src=x onerror=alert(1)>\\n'); text.mark({ start: 0, end: 4 }, 'bold', '<b>'); text.mark({ start: 28, end: 29 }, 'line', '"><b>'); doc.commit(); return w.btoa(String.fromCharCode(...doc.export({ mode: 'update' }))); })`); await op('joan', D, 'change', { update: strange });
	await b.waitUntil(async () => (await textOf('marta')).includes('&lt;img src=x onerror=alert(1)&gt;'), { timeout: 5000 }); assert.equal(await textOf('marta'), await textOf('joan')); assert.ok(!(await run('marta', 'return $("#text img, #text b")')));

	// A long story opens from its last snapshot, and whole without it.
	const story = await run('joan', `return w.eval("import('./lib/loro/index.js')").then(async ({ LoroDoc }) => { const api = await w.eval("import('./__api.js')"); const doc = new LoroDoc(); const text = doc.getText('body'); let done = 0; for (let i = 0; i < 430; i++) { text.insert(text.length, i + ' '); doc.commit(); const end = doc.version().get(doc.peerIdStr); await api.createOperation(a[0], 'change', { update: w.btoa(String.fromCharCode(...doc.export({ mode: 'updates-in-range', spans: [{ id: { peer: doc.peerIdStr, counter: done }, len: end - done }] }))) }); done = end; } return text.toString(); })`, D);
	await b.waitUntil(async () => (await textOf('marta')).includes(story), { timeout: 8000 }); await caretAtEnd('marta'); await write('\nFi'); await b.pause(300); assert.ok(await run('marta', 'return $("#text").lastChild.getBoundingClientRect().bottom <= $("#format").getBoundingClientRect().top'), 'the line being written is over the bar'); await t.shot('long'); await caret('marta', 'tres'); await write('.'); await click('marta', '.page-current .back'); await b.waitUntil(async () => (await opsOf(D, 'sum-up')).some(({ blobs }) => blobs === 1), { timeout: 5000, timeoutMsg: 'no snapshot' });
	const whole = await textOf('joan'); const openCounting = async () => { await sim('{ fails: (method, topicId) => (method === "getLog" && topicId.startsWith("document/") && (window.pages = (window.pages ?? 0) + 1), false) }'); await run('joan', 'w.top.pages = 0'); await reopen('joan', `&route=/document/${document}/`); await until('joan', "$('#text')?.textContent.length > 100"); assert.equal(await textOf('joan'), whole); return run('joan', 'return w.top.pages'); };
	const fromSnapshot = await openCounting(); await run('joan', 'w.top.shared.blobs.clear()'); const fromAll = await openCounting(); assert.ok(fromSnapshot < fromAll, `${fromSnapshot} pages with a snapshot, ${fromAll} without`); await sim('{}');

	// What other tools are told, without Loro: the text of whoever had seen most of it.
	const plain = await run('joan', 'return [...$("#text").children].map(line => line.textContent).join("\\n")'); assert.deepEqual((await ask('marta', 'documents', {})).documents.map(({ id, ...document }) => (assert.match(id, /^hash/), document)), [{ title: 'Acta de la reunió', text: plain }]); assert.equal((await ask('marta', 'documents', { text: 'REUNIO' })).documents.length, 1); assert.equal((await ask('marta', 'documents', { text: 'girafa' })).documents.length, 0);

	// The last changed goes first, though a phone was a year ahead before it.
	await sim('{ clock: { joan: 365 * 864e5 } }'); const other = await op('joan', 'documents/', 'add-document', { after: (await run('marta', 'return w.top.shared.ops.get("documents/").at(-1).hash')) }); await op('joan', 'documents/', 'rename-document', { document: other, title: 'Què ens emportem de viatge, per a tots cinc, si al final hi anem amb tren', after: other }); await op('joan', 'documents/', 'describe-document', { document: other, beginning: 'Passaports\nCarregadors\nCrema de sol, barrets i alguna cosa per llegir durant el camí, que és llarg', after: other });
	const first = who => run(who, 'return $("#documents .item-title").textContent'); await until('marta', "$('#documents .item-title').textContent.startsWith('Què ens')"); await sim('{}'); await t.shot('list');
	await click('marta', '#documents li:nth-child(2) a'); await until('marta', "$('#text')"); await b.pause(400); await run('marta', 'w.focus(); $("#title").focus(); $("#title").select()'); await write('Acta <b>'); await t.shot('title'); await click('marta', '.page-current .back'); await until('marta', "$('.page-current #documents .item-title').textContent === 'Acta <b>'"); await until('joan', "$('#title').value === 'Acta <b>'"); await b.pause(500);

	// Removed while the other writes in it.
	await caret('joan', '429'); await click('marta', '#documents li:first-child a'); await until('marta', "$('#remove')"); assert.ok(!(await run('joan', 'return $("#remove")')), 'only its author removes it'); await b.pause(400); await click('marta', '#remove'); await t.shot('remove'); assert.ok(await run('marta', 'return $(".dialog").textContent.includes("«Acta <b>»")')); await button('marta', 'Esborra'); await until('marta', "$('.page-current #documents')"); await until('joan', "$('.page-current #removed')"); await b.pause(400); await t.shot('removed');
	await reopen('joan', '&route=/document/nothing/'); await until('joan', "$('.page-current #removed')");

	// Without permission to say who they are they can still write, and adding that fails is said.
	await sim('{ fails: m => m === "createOperation" }'); await run('marta', '$(".page-current #add-button").click()'); await until('marta', "$('.toast.modal-in')"); assert.ok(await run('marta', 'return $(".page-current #documents")'), 'nothing opens'); await sim('{}');

	// Slow, and then only to look.
	const list = `w.location.href = "/documents/?readOnly=1&theme=" + a[0] + a[1]`; await sim('{ delay: 150 }'); await run('joan', list, theme, ''); await until('joan', "w.location.search.includes('readOnly') && $('#documents li')"); await t.addingOffersTheApp('joan');
	await run('joan', list, theme, `&route=/document/${other}/`); await until('joan', "$('#text')"); assert.equal(await run('joan', 'return $("#text").contentEditable'), 'false'); assert.ok(!(await run('joan', 'return $("#format, #title, #remove")'))); await sim('{}'); await b.pause(600); await t.shot('read-only');

	const errors = await t.errors(); assert.deepEqual(errors, []); console.log('documents', theme, dark ?? 'light', 'all good');
} catch (e) { console.log('documents', theme, 'FAILED', e.message.slice(0, 600), await t.errors()); await t.shot('failed'); process.exitCode = 1; } finally { await t.close(); }

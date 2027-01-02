// A tool's play page, driven as Marta and Joan. `test/run.sh` starts it all.
import assert from 'node:assert/strict';
import { remote } from 'webdriverio';
export async function open(tool, theme, { dark = false } = {}) {
	const b = await remote({ logLevel: 'error', capabilities: { browserName: 'chrome', 'goog:loggingPrefs': { browser: 'ALL' }, 'goog:chromeOptions': { binary: process.env.CHROME_BIN, args: ['--headless=new', '--no-sandbox', '--window-size=860,900'] }, 'wdio:chromedriverOptions': { binary: process.env.CHROMEDRIVER } } });
	if (dark) await b.sendCommandAndGetResult('Emulation.setEmulatedMedia', { features: [{ name: 'prefers-color-scheme', value: 'dark' }] });
	await b.url(`http://localhost:${process.env.PORT ?? 4180}/#${tool},${theme}`);
	const run = (who, body, ...a) => b.execute(new Function('who', '...a', `const w = document.getElementById(who).contentWindow, d = w.document; const $ = s => d.querySelector(s), all = s => [...d.querySelectorAll(s)]; ${body}`), who, ...a);
	const until = (who, expr, why = expr) => b.waitUntil(() => run(who, `return !!(${expr})`), { timeout: 8000, interval: 80, timeoutMsg: `${tool} ${theme} ${who}: ${why}` });
	const click = async (who, s) => { await until(who, `$('${s}')`); await run(who, '$(a[0]).click()', s); await b.pause(450); };
	const type = (who, s, v) => run(who, '$(a[0]).value = a[1]; $(a[0]).dispatchEvent(new w.Event("input", { bubbles: true })); $(a[0]).dispatchEvent(new w.Event("change", { bubbles: true }))', s, v).then(() => b.pause(120));
	const button = (who, text) => run(who, 'const e = all(".dialog-button, .actions-button").filter(e => e.textContent.trim() === a[0]).at(-1); if (!e) throw new Error("no button " + a[0]); e.click()', text).then(() => b.pause(500));
	/** Says who they are, letting the tool ask the app or writing a name. */
	const allow = who => click(who, '#permission #allow');
	const writeName = async (who, name) => { await click(who, '#permission #deny'); await until(who, "$('.dialog input')"); await b.pause(400); await type(who, '.dialog input', name); await button(who, 'Desa'); };
	const sim = body => b.execute(new Function(`window.sim = ${body}`));
	const op = (who, topic, type, payload) => run(who, 'return w.eval("import(\'./__api.js\')").then(api => api.createOperation(a[0], a[1], a[2])).then(() => w.top.shared.ops.get(a[0]).at(-1).hash)', topic, type, payload);
	/** What a query gives, and what a mutation does, as the page of `who`. */
	const ask = (who, name, input = {}) => run(who, 'return w.eval("import(\'./__api.js\')").then(api => api.get(api.query(a[0], a[1])))', name, input);
	const tell = (who, name, input = {}) => run(who, 'return w.eval("import(\'./__api.js\')").then(api => api.mutate(a[0], a[1]))', name, input);
	/** On the web, without the app: the button that adds is there, and offers it. */
	const addingOffersTheApp = async (who, button = '#add-button') => {
		const offers = () => b.execute(() => window.shared.offers);
		const before = await offers(), address = await run(who, 'return w.shownRoute');
		await click(who, button);
		assert.equal(await offers(), before + 1, 'adding offers the app');
		assert.equal(await run(who, 'return w.shownRoute'), address, 'and opens nothing');
	};
	return { b, ask, tell, addingOffersTheApp, allow, writeName, run, until, click, type, button, sim, op, shot: n => b.saveScreenshot(`${process.env.SHOTS ?? '/tmp'}/${tool}-${theme}${dark ? '-dark' : ''}-${n}.png`), errors: async () => (await b.getLogs('browser')).filter(l => l.level === 'SEVERE' && !l.message.includes('favicon')).map(l => l.message), close: () => b.deleteSession() };
}

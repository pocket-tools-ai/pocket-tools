import { type ChildProcess, execFile, spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import path from 'node:path';
import { promisify } from 'node:util';
import { remote } from 'webdriverio';

import type { ToolApiForTests } from '../../ui/src/lib/e2e.ts';
import type { Desktop } from './desktop.ts';
import { freePort, untilListening } from './ports.ts';
import type { Relay } from './relay.ts';

declare global {
	interface Window {
		appForTests: ToolApiForTests;
	}
}

const ROOT = path.resolve(import.meta.dirname, '../..');
const TARGET = process.env.CARGO_TARGET_DIR ?? path.join(ROOT, 'target');
const BINARY = path.join(TARGET, 'debug', 'einesdebutxaca');
export const UI_TIMEOUT = 20_000;
const QUIT_TIMEOUT = 10_000;

/** Framework7's router ignores taps until a move between pages ends: the
 * app's, or a tool's when the driver is in its frame. */
export async function untilRouterSettled(
	browser: WebdriverIO.Browser,
	timeout = UI_TIMEOUT,
) {
	await browser.waitUntil(
		() =>
			browser.execute(
				() => !document.querySelector('[class*="router-transition"]'),
			),
		{ timeout, timeoutMsg: 'the move between pages never ended' },
	);
}

/** One person's app on their device, driven through the WebDriver server the
 * e2e build embeds. */
export class App {
	private process: ChildProcess;
	readonly browser: WebdriverIO.Browser;

	private constructor(process: ChildProcess, browser: WebdriverIO.Browser) {
		this.process = process;
		this.browser = browser;
	}

	/** `dataDir` is the device: launching again on it is reopening the app.
	 * `desktop` is the session it runs in, which shows its notifications.
	 * `args` are what the system passes, such as a link the person opened. */
	static async launch(
		dataDir: string,
		relay: Relay,
		desktop: Desktop,
		args: string[] = [],
	): Promise<App> {
		const port = await freePort();
		const app = spawn(BINARY, args, {
			stdio: ['ignore', 'pipe', 'pipe'],
			env: {
				...process.env,
				DATA_DIR: dataDir,
				DBUS_SESSION_BUS_ADDRESS: desktop.busAddress,
				SUPABASE_URL: relay.url,
				SUPABASE_KEY: relay.key,
				TAURI_WEBDRIVER_PORT: String(port),
				// Software rendering, as there is no GPU under xvfb.
				WEBKIT_DISABLE_COMPOSITING_MODE: '1',
				WEBKIT_DISABLE_DMABUF_RENDERER: '1',
				LIBGL_ALWAYS_SOFTWARE: '1',
			},
		});
		const log = createWriteStream(path.join(dataDir, 'app.log'), {
			flags: 'a',
		});
		app.stdout?.pipe(log);
		app.stderr?.pipe(log);
		await untilListening(port);
		const browser = await remote({
			hostname: '127.0.0.1',
			port,
			capabilities: { platformName: 'linux' } as WebdriverIO.Capabilities,
			logLevel: 'warn',
			waitforTimeout: UI_TIMEOUT,
		});
		return new App(app, browser);
	}

	/** Waits for the page with this test id, or holding what has it, to be
	 * current, and for the transition to it to end: the router ignores taps
	 * until then. */
	async untilPage(testId: string, timeout = UI_TIMEOUT) {
		// The page under the current one counts as displayed to the driver, so
		// only the router's own mark tells the two apart.
		const onPage = `[data-testid="${testId}"]`;
		await this.browser
			.$(`.page-current${onPage}, .page-current ${onPage}`)
			.waitForDisplayed({ timeout });
		await untilRouterSettled(this.browser, timeout);
	}

	/** As the person switches to the launcher, a tool's window still open
	 * behind it: the system gives the launcher the focus. */
	async focusLauncher() {
		await this.focusWindow('Eines de Butxaca');
		await this.untilToolFocused(false);
	}

	/** As the person switches back to the window of the tool named `name`. */
	async focusTool(name: string) {
		await this.focusWindow(name);
		await this.untilToolFocused(true);
	}

	/** The system tells the app of a change of focus after xdotool returns:
	 * this waits until the tool's window has heard. */
	private async untilToolFocused(focused: boolean) {
		const windows = await this.browser.getWindowHandles();
		const tool = windows.find(window => window.startsWith('tool-'));
		if (!tool) throw new Error('no tool has a window open');
		await this.browser.switchToWindow(tool);
		try {
			await this.browser.waitUntil(
				async () =>
					(await this.browser.execute(() => document.hasFocus())) === focused,
				{ timeoutMsg: `the tool's window never had focus ${focused}` },
			);
		} finally {
			await this.browser.switchToWindow('main');
		}
	}

	private async focusWindow(title: string) {
		const run = promisify(execFile);
		// Both of this app's and of that name: on its own, xdotool takes a
		// window that meets either.
		const { stdout } = await run('xdotool', [
			'search',
			'--all',
			'--onlyvisible',
			'--pid',
			String(this.process.pid),
			'--name',
			`^${title.replace(/[.*+?^${}()|[\]\\]/g, '\\$&')}$`,
		]);
		const [window] = stdout.trim().split('\n');
		if (!window) throw new Error(`the window "${title}" was not found`);
		await run('xdotool', ['windowfocus', '--sync', window]);
	}

	$(testId: string) {
		return this.browser.$(`[data-testid="${testId}"]`);
	}

	async quit() {
		await this.browser.deleteSession().catch(() => {});
		// An app that already exited never says so again.
		const gone = () =>
			this.process.exitCode !== null || this.process.signalCode !== null;
		if (gone()) return;
		const exited = new Promise<boolean>(resolve =>
			this.process.once('exit', () => resolve(true)),
		);
		const within = async (ms: number) => {
			let timer: NodeJS.Timeout | undefined;
			const late = new Promise<boolean>(resolve => {
				timer = setTimeout(resolve, ms, false);
			});
			// Left running, it would keep the spec's process there until it is
			// over.
			return Promise.race([exited, late]).finally(() => clearTimeout(timer));
		};
		this.process.kill();
		if (await within(QUIT_TIMEOUT)) return;
		this.process.kill('SIGKILL');
		if (!(await within(QUIT_TIMEOUT)) && !gone())
			throw new Error('the app never quit');
	}
}

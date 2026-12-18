import { type ChildProcess, spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { remote } from 'webdriverio';

import { UI_TIMEOUT } from './app.ts';
import { freePort, untilListening } from './ports.ts';
import type { Relay } from './relay.ts';

const ROOT = path.resolve(import.meta.dirname, '../..');
const TARGET = process.env.CARGO_TARGET_DIR ?? path.join(ROOT, 'target');
const BINARY = path.join(TARGET, 'debug', 'tool-viewer');

/** The tool viewer, which shows a tool's link to whoever opens it without
 * the app: on this computer, against the same relay as the devices. */
export class Viewer {
	private process: ChildProcess;
	/** Where it answers. */
	readonly url: string;

	private constructor(process: ChildProcess, url: string) {
		this.process = process;
		this.url = url;
	}

	static async start(dir: string, relay: Relay): Promise<Viewer> {
		await mkdir(dir, { recursive: true });
		const port = await freePort();
		const url = `http://127.0.0.1:${port}`;
		const viewer = spawn(BINARY, [], {
			stdio: ['ignore', 'pipe', 'pipe'],
			env: {
				...process.env,
				ADDR: `127.0.0.1:${port}`,
				DATA_DIR: path.join(dir, 'data'),
				PUBLIC_URL: url,
				SUPABASE_URL: relay.url,
				SUPABASE_KEY: relay.key,
			},
		});
		const log = createWriteStream(path.join(dir, 'viewer.log'), { flags: 'a' });
		viewer.stdout?.pipe(log);
		viewer.stderr?.pipe(log);
		await untilListening(port);
		return new Viewer(viewer, url);
	}

	/** The shared link, as this viewer answers it: what the phone's browser
	 * opens where the app is not installed. */
	here(link: string): string {
		const shared = new URL(link);
		return `${this.url}${shared.pathname}${shared.search}`;
	}

	stop() {
		this.process.kill();
	}
}

/** A browser on a phone without the app: Chrome, as small as a phone.
 * CHROME_BIN and CHROMEDRIVER name the ones to use, if given. */
export async function phoneBrowser(): Promise<WebdriverIO.Browser> {
	const binary = process.env.CHROME_BIN;
	const driver = process.env.CHROMEDRIVER;
	return remote({
		capabilities: {
			browserName: 'chrome',
			'goog:chromeOptions': {
				...(binary ? { binary } : {}),
				args: ['--headless=new', '--no-sandbox', '--window-size=412,820'],
			},
			...(driver ? { 'wdio:chromedriverOptions': { binary: driver } } : {}),
		},
		logLevel: 'warn',
		waitforTimeout: UI_TIMEOUT,
	});
}

/** Does `use` inside the tool's frame of the viewer's page, and goes back
 * to the page. */
export async function inViewedTool<T>(
	browser: WebdriverIO.Browser,
	use: () => Promise<T>,
): Promise<T> {
	await browser.switchFrame(browser.$('[data-testid="tool-frame"]'));
	try {
		return await use();
	} finally {
		await browser.switchFrame(null);
	}
}

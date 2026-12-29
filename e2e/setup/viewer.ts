import { type ChildProcess, spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import { mkdir } from 'node:fs/promises';
import path from 'node:path';
import { remote } from 'webdriverio';

import { UI_TIMEOUT } from './app.ts';
import { freePort, untilListening } from './ports.ts';
import { type Relay, againstProduction } from './relay.ts';

const ROOT = path.resolve(import.meta.dirname, '../..');
const TARGET = process.env.CARGO_TARGET_DIR ?? path.join(ROOT, 'target');
const BINARY = path.join(TARGET, 'debug', 'tool-viewer');

export class Viewer {
	private local?: { process: ChildProcess; url: string };

	private constructor(local?: { process: ChildProcess; url: string }) {
		this.local = local;
	}

	static async start(dir: string, relay: Relay): Promise<Viewer> {
		if (againstProduction) return new Viewer();
		await mkdir(dir, { recursive: true });
		const port = await freePort();
		const url = `http://127.0.0.1:${port}`;
		const viewer = spawn(BINARY, [], {
			stdio: ['ignore', 'pipe', 'pipe'],
			env: {
				...process.env,
				ADDR: `127.0.0.1:${port}`,
				DATA_DIR: path.join(dir, 'data'),
				PUBLIC_URLS: url,
				APP_SITES: 'https://pockettools.ai',
				SUPABASE_URL: relay.url,
				SUPABASE_KEY: relay.key,
			},
		});
		const log = createWriteStream(path.join(dir, 'viewer.log'), { flags: 'a' });
		viewer.stdout?.pipe(log);
		viewer.stderr?.pipe(log);
		await untilListening(port);
		return new Viewer({ process: viewer, url });
	}

	urlFor(link: string): string {
		if (!this.local) return link;
		const shared = new URL(link);
		return `${this.local.url}${shared.pathname}${shared.hash}`;
	}

	stop() {
		this.local?.process.kill();
	}
}

const ANDROID_CHROME =
	'Mozilla/5.0 (Linux; Android 10; K) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/140.0.0.0 Mobile Safari/537.36';

export async function phoneBrowser({
	saysItIsAndroid = false,
} = {}): Promise<WebdriverIO.Browser> {
	const binary = process.env.CHROME_BIN;
	const driver = process.env.CHROMEDRIVER;
	return remote({
		capabilities: {
			browserName: 'chrome',
			'goog:chromeOptions': {
				...(binary ? { binary } : {}),
				args: [
					'--headless=new',
					'--no-sandbox',
					'--window-size=412,820',
					...(saysItIsAndroid ? [`--user-agent=${ANDROID_CHROME}`] : []),
				],
			},
			...(driver ? { 'wdio:chromedriverOptions': { binary: driver } } : {}),
		},
		logLevel: 'warn',
		waitforTimeout: UI_TIMEOUT,
	});
}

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

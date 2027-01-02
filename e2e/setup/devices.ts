import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, it } from 'node:test';

import { App } from './app.ts';
import { Desktop } from './desktop.ts';
import { agreeToInstall, fillInIdentity, untilToolShown } from './gestures.ts';
import { type Relay, SYNC_TIMEOUT, relayFromEnvironment } from './relay.ts';
import { Screen } from './screen.ts';

type Skipping = { skip?: string | false };

export function temporaryDevices({ skip: skipAll = false }: Skipping = {}) {
	let dir: string;
	let relay: Relay;
	let screen: Screen | undefined;
	const running = new Map<string, App>();
	const withIdentityFilledIn = new Set<string>();
	// A person's desktop outlives their app: it is still theirs reopened.
	const desktops = new Map<string, Desktop>();
	let failed = false;

	before(async () => {
		dir = await mkdtemp(path.join(tmpdir(), 'eines-e2e-'));
		relay = relayFromEnvironment();
		screen = await Screen.start();
		console.log(`Logs and data are in ${dir}`);
	});

	after(async () => {
		for (const app of running.values()) await app.quit();
		for (const desktop of desktops.values()) desktop.stop();
		screen?.stop();
	});

	async function desktop(person: string): Promise<Desktop> {
		let theirs = desktops.get(person);
		if (!theirs) {
			const device = path.join(dir, person);
			await mkdir(device, { recursive: true });
			theirs = await Desktop.start(device);
			desktops.set(person, theirs);
		}
		return theirs;
	}

	async function quit(person: string) {
		await running.get(person)?.quit();
		running.delete(person);
	}

	/** Launching again reopens the app on the same device. */
	async function launch(
		person: string,
		args: string[] = [],
		through = relay,
	): Promise<App> {
		await quit(person);
		const device = path.join(dir, person);
		await mkdir(device, { recursive: true });
		const app = await App.launch(device, through, await desktop(person), args);
		running.set(person, app);
		if (!withIdentityFilledIn.has(person)) {
			await fillInIdentity(app, person);
			withIdentityFilledIn.add(person);
		}
		return app;
	}

	/** Only to one who launched it before: nothing reaches the relay. */
	const launchOffline = (person: string) =>
		launch(person, [], { ...relay, url: 'http://127.0.0.1:1' });

	async function launchToInstall(person: string, link: string): Promise<App> {
		const app = await launch(person, [link]);
		await agreeToInstall(app, SYNC_TIMEOUT);
		await untilToolShown(app, SYNC_TIMEOUT);
		return app;
	}

	/** Each step builds on the last, so after one fails the rest are skipped. */
	function step(
		name: string,
		run: () => Promise<void>,
		{ skip = skipAll }: Skipping = {},
	) {
		it(name, { skip }, async t => {
			if (failed) return t.skip('an earlier step failed');
			try {
				await run();
			} catch (error) {
				failed = true;
				for (const [person, app] of running) {
					await app.browser
						.saveScreenshot(path.join(dir, `${person}-at-failure.png`))
						.catch(() => {});
				}
				throw error;
			}
		});
	}

	return {
		// A getter: it is made when the spec starts, after it is described.
		get dir() {
			return dir;
		},
		get relay() {
			return relay;
		},
		desktop,
		launch,
		launchOffline,
		launchToInstall,
		quit,
		step,
	};
}

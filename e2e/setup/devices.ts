import { mkdir, mkdtemp } from 'node:fs/promises';
import { tmpdir } from 'node:os';
import path from 'node:path';
import { after, before, it } from 'node:test';

import { App } from './app.ts';
import { Desktop } from './desktop.ts';
import { agreeToInstall, fillInIdentity, untilToolShown } from './gestures.ts';
import { type Relay, SYNC_TIMEOUT, localRelay } from './relay.ts';
import { Screen } from './screen.ts';

/** For the spec being described: a temporary folder holding a device for
 * each person, whose apps are closed when the spec ends. */
export function temporaryDevices() {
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
		relay = localRelay();
		screen = await Screen.start();
		console.log(`Logs and data are in ${dir}`);
	});

	after(async () => {
		for (const app of running.values()) await app.quit();
		for (const desktop of desktops.values()) desktop.stop();
		screen?.stop();
	});

	/** The desktop of the person's device, made the first time it is asked. */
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

	/** The person's device is theirs for the whole spec: launching again is
	 * reopening the app, closed first if it runs. `args` are what the system
	 * passes, such as a link the person opened. */
	async function launch(person: string, args: string[] = []): Promise<App> {
		await running.get(person)?.quit();
		running.delete(person);
		const device = path.join(dir, person);
		await mkdir(device, { recursive: true });
		const app = await App.launch(device, relay, await desktop(person), args);
		running.set(person, app);
		if (!withIdentityFilledIn.has(person)) {
			await fillInIdentity(app, person);
			withIdentityFilledIn.add(person);
		}
		return app;
	}

	/** The person opens the link with the app, to a tool's file or to
	 * someone's shared tool, and says yes to installing it. Someone's tool
	 * comes through the relay, so both waits are as long as syncing takes. */
	async function launchToInstall(person: string, link: string): Promise<App> {
		const app = await launch(person, [link]);
		await agreeToInstall(app, SYNC_TIMEOUT);
		await untilToolShown(app, SYNC_TIMEOUT);
		return app;
	}

	/** Each step builds on the last, so after one fails the rest are skipped,
	 * and what each app showed is kept beside the logs. */
	function step(name: string, run: () => Promise<void>) {
		it(name, async t => {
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
		// Made when the spec starts, so there is none yet while it is described.
		get dir() {
			return dir;
		},
		get relay() {
			return relay;
		},
		desktop,
		launch,
		launchToInstall,
		step,
	};
}

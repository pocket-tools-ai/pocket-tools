import { type ChildProcess, spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import path from 'node:path';

import { freePort, untilListening } from './ports.ts';

// bundles_network_id() in src-tauri/src/sharing.rs, which the mailbox serves
// shared bundles on.
const BUNDLES_NETWORK_ID =
	'bb59802d31b3aaec13add17a681c165f6d9d28293a9f71a186010dc1acb07d4c';

export interface Mailbox {
	url: string;
	stop(): void;
}

/** Dash Chat's mailbox server, which `just e2e` puts at MAILBOX_SERVER. */
export async function startMailbox(dir: string): Promise<Mailbox> {
	const binary = process.env.MAILBOX_SERVER;
	if (!binary) throw new Error('MAILBOX_SERVER is not set: run `just e2e`');
	const port = await freePort();
	const server: ChildProcess = spawn(
		binary,
		[
			'--db-path',
			path.join(dir, 'mailbox.redb'),
			'--addr',
			`127.0.0.1:${port}`,
			'--network-id',
			BUNDLES_NETWORK_ID,
		],
		{ stdio: ['ignore', 'pipe', 'pipe'] },
	);
	const log = createWriteStream(path.join(dir, 'mailbox.log'));
	server.stdout?.pipe(log);
	server.stderr?.pipe(log);
	await untilListening(port);
	return {
		url: `http://127.0.0.1:${port}`,
		stop: () => server.kill(),
	};
}

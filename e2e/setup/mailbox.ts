import { type ChildProcess, spawn } from 'node:child_process';
import { createWriteStream } from 'node:fs';
import path from 'node:path';

import { freePort, untilListening } from './ports.ts';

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

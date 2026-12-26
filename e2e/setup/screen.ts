import { type ChildProcess, spawn } from 'node:child_process';

/** Specs run at once, and on one screen would take the focus from each other. */
export class Screen {
	private server: ChildProcess;

	private constructor(server: ChildProcess) {
		this.server = server;
	}

	static async start(): Promise<Screen> {
		const server = spawn(
			'Xvfb',
			['-displayfd', '1', '-screen', '0', '420x820x24', '-nolisten', 'tcp'],
			{ stdio: ['ignore', 'pipe', 'ignore'] },
		);
		// It picks a free number, and prints it once it listens.
		const number = await new Promise<string>((resolve, reject) => {
			server.stdout!.once('data', data => resolve(String(data).trim()));
			server.once('error', reject);
			server.once('exit', code =>
				reject(new Error(`Xvfb exited with ${code}`)),
			);
		});
		process.env.DISPLAY = `:${number}`;
		// xvfb-run's is for the screen it made.
		delete process.env.XAUTHORITY;
		return new Screen(server);
	}

	stop() {
		this.server.kill();
	}
}

import { connect, createServer } from 'node:net';

export function freePort(): Promise<number> {
	return new Promise((resolve, reject) => {
		const server = createServer();
		server.once('error', reject);
		server.listen(0, '127.0.0.1', () => {
			const address = server.address();
			server.close(() =>
				typeof address === 'object' && address
					? resolve(address.port)
					: reject(new Error('no port was given')),
			);
		});
	});
}

function accepts(port: number): Promise<boolean> {
	return new Promise(resolve => {
		const socket = connect(port, '127.0.0.1');
		socket.once('connect', () => {
			socket.destroy();
			resolve(true);
		});
		socket.once('error', () => resolve(false));
	});
}

export async function untilListening(port: number, timeoutMs = 60_000) {
	const deadline = Date.now() + timeoutMs;
	while (!(await accepts(port))) {
		if (Date.now() > deadline) {
			throw new Error(`nothing listened on port ${port} in time`);
		}
		await new Promise(resolve => setTimeout(resolve, 200));
	}
}

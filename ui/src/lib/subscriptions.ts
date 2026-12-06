import { Channel, Resource, invoke } from '@tauri-apps/api/core';

/** What a `#[subscription]` command sends: a value, or the error it ended with. */
type Message<T> = { Ok: T } | { Err: string };

/**
 * Listens to a `#[subscription]` command of tauri-plugin-subscriptions and
 * returns the function that ends it, in the backend too. A stream that fails
 * sends its error and ends.
 */
export function subscribe<T>(
	command: string,
	args: Record<string, unknown>,
	onValue: (value: T) => void,
): () => void {
	const channel = new Channel<Message<T>>(message => {
		if ('Ok' in message) onValue(message.Ok);
		else console.error(`${command} failed`, message.Err);
	});
	const opened = invoke<number>(command, { ...args, onEvent: channel });
	opened.catch(error => console.error(`Failed to open ${command}`, error));
	return () => {
		opened.then(resourceId => new Resource(resourceId).close()).catch(() => {});
	};
}

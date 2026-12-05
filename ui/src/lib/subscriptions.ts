import { Channel, Resource, invoke } from '@tauri-apps/api/core';

type Close = () => void;

/**
 * Listens to a `#[subscription]` command of tauri-plugin-subscriptions and
 * returns the function that ends it, in the backend too.
 */
function openSubscription<T>(
	command: string,
	args: Record<string, unknown>,
	onMessage: (message: T) => void,
): Close {
	const channel = new Channel<T>(onMessage);
	const opened = invoke<number>(command, { ...args, onEvent: channel });
	opened.catch(error => console.error(`Failed to open ${command}`, error));
	return () => {
		opened.then(resourceId => new Resource(resourceId).close()).catch(() => {});
	};
}

/** For streams where every message is the whole current value. */
export function subscribeReplaced<T>(
	command: string,
	args: Record<string, unknown>,
	onValue: (value: T) => void,
): Close {
	return openSubscription(command, args, onValue);
}

/**
 * For streams that send everything first and then only what was added:
 * `onList` always receives the whole list so far.
 */
export function subscribeAppended<T>(
	command: string,
	args: Record<string, unknown>,
	onList: (list: T[]) => void,
): Close {
	let list: T[] = [];
	return openSubscription<T[]>(command, args, added => {
		list = [...list, ...added];
		onList(list);
	});
}

import { subscribeLogs } from '../__eines/api.js';
import { reactive, signal } from './signalium.js';

/** A signal holding the topic's logs, one per author, kept up to date. */
export function logs(ref) {
	const received = signal([]);
	subscribeLogs(ref, logs => (received.value = logs));
	return received;
}

/**
 * Every operation of the topic in one list, in an order that is the same on
 * every device: by time, with the hash settling ties.
 */
export function ops(ref) {
	const topicLogs = logs(ref);
	return reactive(() =>
		topicLogs.value
			.flatMap(log => log.ops)
			.sort(
				(a, b) => a.timestamp - b.timestamp || a.hash.localeCompare(b.hash),
			),
	);
}

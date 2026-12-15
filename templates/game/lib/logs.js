import { topicLogs } from '../__api.js';
import { reactive, signal } from './signalium.js';

/** A signal holding the topic's logs, kept up to date. */
export function logs(topicId) {
	const received = signal([]);
	topicLogs(topicId, logs => (received.value = logs));
	return received;
}

/**
 * Every operation of the topic in one list, in an order that is the same on
 * every device: by time, with the hash settling ties.
 */
export function ops(topicId) {
	const received = logs(topicId);
	return reactive(() =>
		received.value
			.flatMap(log => log.ops)
			.sort(
				(a, b) => a.timestamp - b.timestamp || a.hash.localeCompare(b.hash),
			),
	);
}

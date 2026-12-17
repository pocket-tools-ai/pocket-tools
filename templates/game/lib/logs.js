import { topicLogs } from '../__api.js';
import { reactive, signal } from './signalium.js';

/**
 * Every operation of the topic in one list, in an order that is the same on
 * every device: by time, with the hash settling ties.
 */
export function ops(topicId) {
	const received = signal([]);
	topicLogs(topicId, (_logs, inOrder) => (received.value = inOrder));
	return reactive(() => received.value);
}

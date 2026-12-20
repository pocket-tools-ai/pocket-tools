import { topicLogs } from '../__api.js';
import { reactive, signal } from './signalium.js';

/**
 * Every operation of the topic in one list, in an order that is the same on
 * every device: by time, with the hash settling ties. Its `loaded` resolves
 * once the operations there are so far are in, so a screen drawn from them
 * can wait to show what there is rather than an empty start.
 */
export function ops(topicId) {
	const received = signal([]);
	let loaded;
	const allLoaded = new Promise(resolve => (loaded = resolve));
	topicLogs(topicId, (_logs, inOrder) => {
		received.value = inOrder;
		loaded();
	});
	const all = reactive(() => received.value);
	all.loaded = allLoaded;
	return all;
}

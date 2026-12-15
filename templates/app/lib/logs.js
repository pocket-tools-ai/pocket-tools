import { topicLogs, topic } from '../__api.js';

// Every device sees the same operations in the same order.
function inOrder(logs) {
	return logs.flatMap(log => log.ops).sort((a, b) => a.timestamp - b.timestamp || a.hash.localeCompare(b.hash));
}

// One per topic on show, however many components read it.
const openTopics = new Map();

/**
 * What a type of topic works out from its operations, said once:
 * `const commentsOf = topicStores('comments', { count: ops => ops.length })`.
 * A component then opens the topic of a key with what it was given,
 * `const { count, topicId } = await commentsOf(context, item.hash)`, and
 * redraws whenever `count.value` changes. Components on the same topic share
 * one subscription, which closes when the last of them goes.
 */
export function topicStores(topicType, derived) {
	const worked = ops => Object.fromEntries(Object.entries(derived).map(([name, from]) => [name, from(ops)]));

	return async function openTopic({ $ref, $onBeforeUnmount }, key = '') {
		const topicId = await topic(topicType, key);
		if (!openTopics.has(topicId)) {
			const opened = { values: worked([]), readers: new Set() };
			opened.close = topicLogs(topicId, logs => {
				opened.values = worked(inOrder(logs));
				opened.readers.forEach(show => show(opened.values));
			});
			openTopics.set(topicId, opened);
		}
		const open = openTopics.get(topicId);

		// A component redraws when one of its refs is given a value.
		const refs = Object.fromEntries(Object.keys(derived).map(name => [name, $ref(open.values[name])]));
		const show = values => Object.keys(refs).forEach(name => (refs[name].value = values[name]));
		open.readers.add(show);
		$onBeforeUnmount(() => {
			open.readers.delete(show);
			if (open.readers.size > 0) return;
			open.close();
			openTopics.delete(topicId);
		});
		return { topicId, ...refs };
	};
}

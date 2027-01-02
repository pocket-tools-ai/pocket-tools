const PAGE = 500;

// Apart from its messages: it may have been said thousands of them ago, so each
// log is read whole, a page at a time, and only what is about the group is kept.
export function query({ conversation }, ctx) {
	if (!ctx.query('my-conversations').includes(conversation)) return { isGroup: false };
	const logs = ctx.allLogsForTopic(conversation).map(({ logId, length }) => {
		const kept = [];
		for (let from = 0; from < length; from += PAGE) {
			const page = ctx.getLog(conversation, logId, from, Math.min(from + PAGE, length));
			kept.push(...page.filter(({ type }) => type !== 'send' && type !== 'delete-message'));
		}
		return kept;
	});
	const ops = ctx.query('in-order', { logs });
	const group = { isGroup: ops.length > 0 };
	for (const { hash, type, payload, blobs } of ops) {
		if (type !== 'start-group' && type !== 'edit-group') continue;
		group.lastEdit = hash;
		if (payload.name) group.name = payload.name.trim();
		if (blobs.length > 0) group.picture = blobs[0];
	}
	return group;
}

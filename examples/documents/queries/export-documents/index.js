// They weigh, with all that was ever written: one is enough for an answer. Loro,
// which merges what each one wrote, is only in the page: whoever asks does.
export function query({ from = 0 }, ctx) {
	const inOrder = ctx.operationsInOrder(ctx.topic('documents')).filter(({ type }) => type === 'add-document').map(({ hash }) => hash);
	const byHash = new Map(ctx.query('all-documents').map(document => [document.hash, document]));
	const all = inOrder.filter(hash => byHash.has(hash));
	const documents = all.slice(from, from + 1).map(hash => ({ title: byHash.get(hash).title, updates: updatesOf(hash, ctx) }));
	return { documents, ...(from + 1 < all.length && { next: from + 1 }) };
}

function updatesOf(document, ctx) {
	const topic = ctx.topic('document', document);
	const ops = ctx.allLogsForTopic(topic).flatMap(({ logId, length }) => ctx.getLog(topic, logId, 0, length));
	return ops.filter(({ type }) => type === 'change').map(({ payload }) => payload.update);
}

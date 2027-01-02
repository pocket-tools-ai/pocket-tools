export function mutate({ document, text, edits, beginning, snapshot }, ctx) {
	const topic = ctx.topic('document', document);
	const blobs = snapshot ? [ctx.storeBlob(snapshot, { topic })] : [];
	ctx.createOperation(topic, 'sum-up', { text, edits }, { blobs });
	ctx.createOperation(ctx.topic('documents'), 'describe-document', { document, beginning, ...afterLatest(ctx) });
}

// Naming the latest there is puts one after it, whatever the clocks say.
function afterLatest(ctx) {
	const latest = ctx.operationsInOrder(ctx.topic('documents')).at(-1);
	return latest ? { after: latest.hash } : {};
}

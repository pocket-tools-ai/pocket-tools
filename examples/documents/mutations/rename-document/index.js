export function mutate({ document, title }, ctx) {
	ctx.createOperation(ctx.topic('documents'), 'rename-document', { document, title, ...afterLatest(ctx) });
}

// Naming the latest there is puts one after it, whatever the clocks say.
function afterLatest(ctx) {
	const latest = ctx.operationsInOrder(ctx.topic('documents')).at(-1);
	return latest ? { after: latest.hash } : {};
}

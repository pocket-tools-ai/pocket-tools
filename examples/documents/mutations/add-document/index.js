export function mutate(_input, ctx) {
	return ctx.createOperation(ctx.topic('documents'), 'add-document', afterLatest(ctx)).hash;
}

// Naming the latest there is puts one after it, whatever the clocks say.
function afterLatest(ctx) {
	const latest = ctx.operationsInOrder(ctx.topic('documents')).at(-1);
	return latest ? { after: latest.hash } : {};
}

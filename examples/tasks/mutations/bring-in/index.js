export function mutate({ original }, ctx) {
	if (ctx.query('items').length > 0) return 0;
	const items = ctx.topic('items');
	const brought = whatTheOriginalHas(original, ctx);
	for (const { text, done } of brought) {
		const { hash } = ctx.createOperation(items, 'add-item', { text });
		if (done) ctx.createOperation(items, 'check-item', { item: hash, done });
	}
	return brought.length;
}

function whatTheOriginalHas(original, ctx) {
	try {
		return ctx.queryTool('export-task-list', {}, { tool: original }).items;
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
		return [];
	}
}

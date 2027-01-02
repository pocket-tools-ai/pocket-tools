export function mutate({ original }, ctx) {
	if (ctx.query('items').length > 0) return;
	try {
		bringIn(original, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
	}
}

function bringIn(original, ctx) {
	writeAll(ctx.queryTool('export-pantry', {}, { tool: original }), ctx);
}

function writeAll({ items }, ctx) {
	const topic = ctx.topic('items');
	for (const item of items) {
		// Nothing is added at 0: it runs out just after.
		const added = ctx.createOperation(topic, 'add-item', { ...item, quantity: item.quantity || 1 });
		if (item.quantity === 0) ctx.createOperation(topic, 'change-quantity', { item: added.hash, by: -1 });
	}
}

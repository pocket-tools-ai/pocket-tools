export function mutate({ original }, ctx) {
	if (ctx.operationsInOrder(ctx.topic('bookings')).length > 0) return;
	try {
		bringIn(original, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
	}
}

function bringIn(original, ctx) {
	writeAll(ctx.queryTool('export-things-to-book', {}, { tool: original }), ctx);
}

function writeAll({ things }, ctx) {
	for (const thing of things) ctx.createOperation(ctx.topic('bookings'), 'add-thing', thing);
}

export function mutate({ original }, ctx) {
	if (ctx.operationsInOrder(ctx.topic('recipes')).length > 0) return;
	try {
		bringIn(original, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
	}
}

function bringIn(original, ctx) {
	let from;
	do {
		const part = ctx.queryTool('export-recipe-book', from === undefined ? {} : { from }, { tool: original });
		writeAll(part, ctx);
		from = part.next;
	} while (from !== undefined);
}

function writeAll({ recipes }, ctx) {
	const topic = ctx.topic('recipes');
	for (const { photo, ...recipe } of recipes) {
		const blobs = photo ? [ctx.storeBlob(photo, { topic, mime: 'image/jpeg' })] : [];
		ctx.createOperation(topic, 'add-recipe', recipe, { blobs });
	}
}

export function mutate({ original }, ctx) {
	if (ctx.query('all-events').length > 0) return;
	try {
		bringIn(original, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
	}
}

function bringIn(original, ctx) {
	writeAll(ctx.queryTool('export-calendar', {}, { tool: original }), ctx);
}

function writeAll({ events }, ctx) {
	for (const event of events) ctx.createOperation(ctx.topic('events'), 'add-event', event);
}

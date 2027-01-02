// A mutation writes up to 1000.
const MOST_AT_ONCE = 900;

export function mutate({ original, next }, ctx) {
	if (!next && ctx.operationsInOrder(ctx.topic('boards')).length > 0) return null;
	try {
		return bringIn(original, next, ctx);
	} catch (error) {
		// What the app says when the person did not let it.
		if (error.message !== 'no other tool answers this') throw error;
		return null;
	}
}

// The original gives a board each time.
function bringIn(original, { from = 0, board, strokesDone = 0 } = {}, ctx) {
	const topic = ctx.topic('boards');
	const write = (type, payload) => ctx.createOperation(topic, type, payload).hash;
	let left = MOST_AT_ONCE;
	for (;;) {
		const { boards: [given], next } = ctx.queryTool('export-whiteboards', from === 0 ? {} : { from }, { tool: original });
		if (!given) return null;
		if (!board) {
			board = write('add-board', {});
			if (given.name) write('rename-board', { board, name: given.name });
			left -= 2;
		}
		const strokes = given.strokes.slice(strokesDone, strokesDone + left);
		for (const stroke of strokes) write('add-stroke', { board, ...stroke });
		strokesDone += strokes.length;
		left -= strokes.length;
		if (strokesDone < given.strokes.length) return { from, board, strokesDone };
		if (next === undefined) return null;
		[from, board, strokesDone] = [next, undefined, 0];
		if (left <= 2) return { from };
	}
}

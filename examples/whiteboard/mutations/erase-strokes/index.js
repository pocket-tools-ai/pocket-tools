// As many as the rule takes.
const MOST_AT_ONCE = 500;

export function mutate({ board, strokes }, ctx) {
	let last;
	for (let from = 0; from < strokes.length; from += MOST_AT_ONCE) {
		last = ctx.createOperation(ctx.topic('boards'), 'erase-strokes', { board, strokes: strokes.slice(from, from + MOST_AT_ONCE) });
	}
	return last.position;
}

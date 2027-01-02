export function validate(op, ctx) {
	const action = ctx.get(op.payload.action);
	return ['add-stroke', 'erase-strokes'].includes(action.type) && action.author === op.author;
}

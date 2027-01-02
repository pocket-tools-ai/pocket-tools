export function validate(op, ctx) {
	const { item, text, after } = op.payload;
	if (ctx.get(item).type !== 'add-item' || text.trim().length === 0) return false;
	if (after === undefined) return true;
	const earlier = ctx.get(after);
	return earlier.type === 'edit-item' && earlier.payload.item === item;
}

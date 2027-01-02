export function validate(op, ctx) {
	const { item, after } = op.payload;
	if (ctx.get(item).type !== 'add-item') return false;
	if (after === undefined) return true;
	const earlier = ctx.get(after);
	return earlier.type === 'check-item' && earlier.payload.item === item;
}

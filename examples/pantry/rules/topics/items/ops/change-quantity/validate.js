function isChangeOf(item, { type, payload }) {
	return (type === 'edit-item' || type === 'change-quantity') && payload.item === item;
}

// Two people may each take the last one: that there is never less than nothing
// is for the page to work out, not for a rule that sees only this change.
export function validate(op, ctx) {
	const { item, by, after } = op.payload;
	if (by === 0 || ctx.get(item).type !== 'add-item') return false;
	return after === undefined || isChangeOf(item, ctx.get(after));
}

export function validate(op, ctx) {
	const { text, after } = op.payload;
	return text.trim().length > 0 && (after === undefined || ctx.get(after).type !== 'delete-message');
}

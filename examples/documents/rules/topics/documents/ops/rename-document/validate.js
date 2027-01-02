export function validate(op, ctx) {
	const { document, title, after } = op.payload;
	if (ctx.get(document).type !== 'add-document' || title.trim().length === 0) return false;
	return after === undefined || Boolean(ctx.get(after));
}

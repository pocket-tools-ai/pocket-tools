export function validate(op, ctx) {
	const { document, after } = op.payload;
	if (ctx.get(document).type !== 'add-document') return false;
	return after === undefined || Boolean(ctx.get(after));
}

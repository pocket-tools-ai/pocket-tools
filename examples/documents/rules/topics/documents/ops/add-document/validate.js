export function validate(op, ctx) {
	const { after } = op.payload;
	return after === undefined || Boolean(ctx.get(after));
}

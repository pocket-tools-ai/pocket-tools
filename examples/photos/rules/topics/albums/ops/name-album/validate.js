export function validate(op, ctx) {
	const { name, after } = op.payload;
	return name.trim().length > 0 && (after === undefined || ctx.get(after).type === 'name-album');
}

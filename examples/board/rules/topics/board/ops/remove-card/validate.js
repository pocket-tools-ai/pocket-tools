export function validate(op, ctx) {
	return ctx.get(op.payload.card).type === 'add-card';
}

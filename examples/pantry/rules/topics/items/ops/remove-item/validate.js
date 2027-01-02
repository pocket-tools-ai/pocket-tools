export function validate(op, ctx) {
	return ctx.get(op.payload.item).type === 'add-item';
}

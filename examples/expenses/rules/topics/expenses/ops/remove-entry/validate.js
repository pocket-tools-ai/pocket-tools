export function validate(op, ctx) {
	return ['add-expense', 'add-payment'].includes(ctx.get(op.payload.entry).type);
}

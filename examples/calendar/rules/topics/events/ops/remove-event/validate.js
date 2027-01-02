export function validate(op, ctx) {
	return ctx.get(op.payload.event).type === 'add-event';
}

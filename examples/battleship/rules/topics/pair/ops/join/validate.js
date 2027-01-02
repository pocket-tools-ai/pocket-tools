export function validate(op, ctx) {
	const start = ctx.get(op.payload.after);
	return start.type === 'start' && start.author !== op.author;
}

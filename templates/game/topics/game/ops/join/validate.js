export function validate(op, ctx) {
	const start = ctx.get(op.payload.start);
	return start.type === 'start' && start.author !== op.author;
}

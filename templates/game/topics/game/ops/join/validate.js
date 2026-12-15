export function validate(op, ctx) {
	const start = ctx.get(op.payload.start);
	return start !== null && start.type === 'start' && start.author !== op.author;
}

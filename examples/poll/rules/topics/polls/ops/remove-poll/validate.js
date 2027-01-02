export function validate(op, ctx) {
	const poll = ctx.get(op.payload.poll);
	return poll.type === 'add-poll' && poll.author === op.author;
}

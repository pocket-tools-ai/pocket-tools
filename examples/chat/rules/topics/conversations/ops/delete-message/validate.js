// A change of who is in is told before it is made, and taken back if it fails.
export function validate(op, ctx) {
	const { type, author } = ctx.get(op.payload.message);
	return ['send', 'tell-membership'].includes(type) && author === op.author;
}

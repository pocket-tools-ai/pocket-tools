// Whether the poll is closed is not for this rule, which cannot see it: closing
// names the votes that count.
export function validate(op, ctx) {
	const poll = ctx.get(op.payload.poll);
	if (poll.type !== 'add-poll') return false;
	const { options } = op.payload;
	if (!poll.payload.allowsSeveral && options.length !== 1) return false;
	return options.every(option => option < poll.payload.options.length);
}

// Who is in is what the app says: this only tells it, in its author's name.
export function validate(op, ctx) {
	const { change, member, after } = op.payload;
	const isAboutSomeoneElse = member !== undefined && member !== op.author;
	return (change === 'left' ? member === undefined : isAboutSomeoneElse) && (after === undefined || ctx.get(after).type !== 'delete-message');
}

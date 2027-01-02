// Who is in is what the app says. This tells it to what cannot ask the app,
// and only oneself can say of oneself that they are gone.
export function validate(op, ctx) {
	const { member, isIn, after } = op.payload;
	if (!isIn && member !== op.author) return false;
	if (after === undefined) return true;
	const earlier = ctx.get(after);
	return earlier.type === 'tell-membership' && earlier.payload.member === member;
}

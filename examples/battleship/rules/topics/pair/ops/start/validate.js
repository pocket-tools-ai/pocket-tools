// A rule does not know whose topic it is in, nor whether another match had
// started: `matches.js` leaves out what is not of the two, and what starts
// before the match it follows is over.
export function validate(op, ctx) {
	const { after } = op.payload;
	return after === undefined || ctx.get(after).payload.result === 'sunk';
}

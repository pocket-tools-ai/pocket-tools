// That these are the ships promised, and that the answers were true, each device
// works out (`cheatersIn`): refused here, a false one would only go unseen.
export function validate(op, ctx) {
	return ctx.get(op.payload.after).payload.result === 'sunk';
}

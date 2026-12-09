export function validate(op, ctx) {
	// Anyone may suggest a change, to a version that exists.
	const basedOn = ctx.get(op.payload.basedOn);
	return basedOn !== null && basedOn.type === 'version';
}

export function validate(op, ctx) {
	const thing = ctx.get(op.payload.thing);
	return thing.type === 'add-thing' && thing.author === op.author;
}

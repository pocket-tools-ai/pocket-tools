export function mutate(stroke, ctx) {
	const { hash, position } = ctx.createOperation(ctx.topic('boards'), 'add-stroke', stroke);
	return { hash, position };
}

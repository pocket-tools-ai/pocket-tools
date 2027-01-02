export function mutate({ name }, ctx) {
	ctx.createOperation(ctx.topic('board'), 'add-column', { name });
}

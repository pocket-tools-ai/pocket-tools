export function mutate({ name }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'set-name', { name });
}

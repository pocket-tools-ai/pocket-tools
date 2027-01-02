export function mutate({ entry }, ctx) {
	ctx.createOperation(ctx.topic('expenses'), 'remove-entry', { entry });
}

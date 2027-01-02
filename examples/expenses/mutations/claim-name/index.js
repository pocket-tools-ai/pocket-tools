export function mutate({ name }, ctx) {
	ctx.createOperation(ctx.topic('expenses'), 'claim-name', { name });
}

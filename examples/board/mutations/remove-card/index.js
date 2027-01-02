export function mutate({ card }, ctx) {
	ctx.createOperation(ctx.topic('board'), 'remove-card', { card });
}

export function mutate(card, ctx) {
	ctx.createOperation(ctx.topic('board'), 'add-card', card);
}

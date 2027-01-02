export function mutate({ item }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'remove-item', { item });
}

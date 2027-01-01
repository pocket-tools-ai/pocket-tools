export function mutate({ item, text }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'edit-item', { item, text });
}

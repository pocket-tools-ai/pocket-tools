export function mutate({ item, done }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'check-item', { item, done });
}

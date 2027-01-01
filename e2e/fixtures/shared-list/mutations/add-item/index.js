export function mutate({ text }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'add-item', { text });
}

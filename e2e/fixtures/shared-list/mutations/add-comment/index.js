export function mutate({ item, text }, ctx) {
	ctx.createOperation(ctx.topic('comments', item), 'add-comment', { text });
}

// Each item's comments are a topic of their own, keyed by the item's hash.
export function query({ item }, ctx) {
	return ctx
		.operationsInOrder(ctx.topic('comments', item))
		.map(({ hash, author, payload }) => ({ hash, author, text: payload.text }));
}

export function query(_input, ctx) {
	const items = new Map();
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('items'))) {
		if (type === 'add-item') items.set(hash, { hash, author, text: payload.text.trim(), done: false });
		if (type === 'remove-item') items.delete(payload.item);
		const item = items.get(payload.item);
		if (type === 'edit-item' && item) Object.assign(item, { text: payload.text.trim(), lastEdit: hash });
		if (type === 'check-item' && item) Object.assign(item, { done: payload.done, lastCheck: hash });
	}
	return [...items.values()];
}

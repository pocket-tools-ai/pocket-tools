export function query(_input, ctx) {
	const items = new Map();
	// The app keeps no names: each person sets theirs, and the latest one counts.
	const names = {};
	// The rules let only an item's author edit or remove it, so each operation
	// here can be applied. One about an item always comes after it.
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('items'))) {
		if (type === 'add-item') items.set(hash, { hash, author, text: payload.text.trim(), done: false });
		if (type === 'remove-item') items.delete(payload.item);
		if (type === 'set-name') names[author] = payload.name.trim();
		const item = items.get(payload.item);
		if (!item) continue;
		if (type === 'edit-item') item.text = payload.text.trim();
		if (type === 'check-item') item.done = payload.done;
	}
	return { items: [...items.values()].sort((a, b) => a.done - b.done), names, me: ctx.me() };
}

const rounded = quantity => Math.round(quantity * 1000) / 1000;

export function query(_input, ctx) {
	const me = ctx.me();
	const items = new Map();
	for (const { hash, author, type, payload } of ctx.operationsInOrder(ctx.topic('items'))) {
		if (type === 'add-item') items.set(hash, { ...payload, name: payload.name.trim(), quantity: rounded(payload.quantity), hash, timesIChangedQuantity: 0 });
		if (type === 'remove-item') items.delete(payload.item);
		const item = items.get(payload.item);
		if (!item) continue;
		item.lastChange = hash;
		if (type === 'edit-item') {
			const { name = item.name, unit = item.unit, expires = item.expires } = payload;
			Object.assign(item, { name: name.trim(), unit, ...(expires !== undefined && { expires }) });
		}
		if (type === 'change-quantity') {
			item.quantity = Math.max(0, rounded(item.quantity + payload.by));
			// What is bought next will have another day.
			if (item.quantity === 0) item.expires = null;
			if (author === me) item.timesIChangedQuantity++;
		}
	}
	return [...items.values()];
}

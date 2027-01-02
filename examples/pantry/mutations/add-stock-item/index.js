export function mutate({ name, quantity, unit = 'unitats', expires }, ctx) {
	ctx.createOperation(ctx.topic('items'), 'add-item', { name: name.trim(), quantity, unit, ...(expires && { expires }) });
	return { added: 1 };
}

export function mutate({ titles }, ctx) {
	for (const title of titles) ctx.createOperation(ctx.topic('items'), 'add-item', { text: title.trim() });
	return { added: titles.length };
}

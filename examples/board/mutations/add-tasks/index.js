// At the end of the first column.
export function mutate({ titles }, ctx) {
	const [{ id: column, cards }] = ctx.query('columns');
	const last = cards.at(-1)?.position ?? 0;
	titles.forEach((title, index) => ctx.createOperation(ctx.topic('board'), 'add-card', { title: title.trim(), column, position: last + 1 + index }));
	return { added: titles.length };
}

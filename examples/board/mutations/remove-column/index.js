export function mutate({ column, cardsTo }, ctx) {
	const columns = ctx.query('columns');
	const cardsOf = wanted => columns.find(({ id }) => id === wanted)?.cards ?? [];
	const moveBy = 1 + (cardsOf(cardsTo).at(-1)?.position ?? 0) - (cardsOf(column)[0]?.position ?? 0);
	ctx.createOperation(ctx.topic('board'), 'remove-column', { column, cardsTo, moveBy });
}

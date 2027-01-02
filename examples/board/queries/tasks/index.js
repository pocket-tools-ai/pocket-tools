export function query({ done }, ctx) {
	const cards = ctx.query('columns').flatMap(column => column.cards).filter(card => done === undefined || card.done === done);
	return { tasks: cards.map(({ hash, title, done, due }) => ({ id: hash, title, done, ...(due && { due }) })) };
}

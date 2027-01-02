// The cards with a day to be done by.
export function query({ from, to }, ctx) {
	const cards = ctx.query('columns').flatMap(column => column.cards).filter(({ due }) => due && due >= from && due <= to);
	return { events: cards.map(({ hash, title, due, done }) => ({ id: hash, title, day: due, done })) };
}

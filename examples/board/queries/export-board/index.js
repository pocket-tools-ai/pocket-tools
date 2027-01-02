const START_COLUMNS = ['todo', 'doing', 'done'];

export function query(_input, ctx) {
	const portable = ({ title, notes, due, done }) => ({ title, ...(notes && { notes }), ...(due && { due }), done });
	return { columns: ctx.query('columns').map(({ id, name, cards }) => ({ ...(START_COLUMNS.includes(id) && { start: id }), name, cards: cards.map(portable) })) };
}

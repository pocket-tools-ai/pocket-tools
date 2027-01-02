export function query({ name }, ctx) {
	const has = board => name === undefined || board.name.toLowerCase().includes(name.trim().toLowerCase());
	return { drawings: ctx.query('all-boards').reverse().filter(has).map(({ hash, name, strokes }) => ({ id: hash, name, strokes: strokes.length })) };
}

export function query({ done }, ctx) {
	const items = ctx.query('items').filter(item => done === undefined || item.done === done);
	return { tasks: items.map(({ hash, text, done }) => ({ id: hash, title: text, done })) };
}

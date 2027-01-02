export function query({ from, to }, ctx) {
	const events = ctx.query('all-events').filter(({ day }) => day >= from && day <= to);
	return { events: events.map(({ hash, title, day, start, end }) => ({ id: hash, title, day, ...(start && { start }), ...(start && end >= start && { end }) })) };
}

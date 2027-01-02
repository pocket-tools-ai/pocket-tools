export function query(_input, ctx) {
	return { events: ctx.query('all-events').map(({ title, day, start, end }) => ({ title, day, ...(start && { start }), ...(start && end >= start && { end }) })) };
}

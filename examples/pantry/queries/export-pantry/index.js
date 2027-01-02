export function query(_input, ctx) {
	return { items: ctx.query('items').map(({ name, quantity, unit, expires }) => ({ name, quantity, unit, ...(expires && { expires }) })) };
}

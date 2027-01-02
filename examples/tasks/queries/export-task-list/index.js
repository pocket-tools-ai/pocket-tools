export function query(_input, ctx) {
	return { items: ctx.query('items').map(({ text, done }) => ({ text, done })) };
}

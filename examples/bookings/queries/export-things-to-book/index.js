export function query(_input, ctx) {
	return { things: ctx.query('slots-booked').things.map(({ name, opens, closes, slotMinutes }) => ({ name, opens, closes, slotMinutes })) };
}

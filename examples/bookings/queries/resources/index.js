export function query(_input, ctx) {
	return { resources: ctx.query('slots-booked').things.map(({ hash, name, opens, closes, slotMinutes }) => ({ id: hash, name, opens, closes, slot_minutes: slotMinutes })) };
}

export function mutate({ resource: thing, day, start }, ctx) {
	const { things, bookings } = ctx.query('slots-booked');
	const isTaken = bookings.some(booking => booking.thing.hash === thing && booking.day === day && booking.start === start);
	if (isTaken || !things.some(({ hash }) => hash === thing)) return { added: 0 };
	ctx.createOperation(ctx.topic('bookings'), 'book-slot', { thing, day, start });
	return { added: 1 };
}

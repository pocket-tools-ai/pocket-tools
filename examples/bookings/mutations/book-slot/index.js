export function mutate({ thing, day, start }, ctx) {
	const { things, bookings } = ctx.query('slots-booked');
	if (!things.some(({ hash }) => hash === thing)) return 'gone';
	if (bookings.some(booking => booking.thing.hash === thing && booking.day === day && booking.start === start)) return 'taken';
	ctx.createOperation(ctx.topic('bookings'), 'book-slot', { thing, day, start });
	return 'booked';
}

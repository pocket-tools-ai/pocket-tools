export function mutate({ booking }, ctx) {
	ctx.createOperation(ctx.topic('bookings'), 'cancel-booking', { booking });
}

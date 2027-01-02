export function mutate({ thing }, ctx) {
	ctx.createOperation(ctx.topic('bookings'), 'remove-thing', { thing });
}

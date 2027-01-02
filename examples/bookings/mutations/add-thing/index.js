export function mutate(thing, ctx) {
	return ctx.createOperation(ctx.topic('bookings'), 'add-thing', thing).hash;
}

export function validate(op, ctx) {
	const booking = ctx.get(op.payload.booking);
	return booking.type === 'book-slot' && booking.author === op.author;
}

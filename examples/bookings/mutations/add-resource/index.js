export function mutate({ name, opens, closes, slot_minutes }, ctx) {
	ctx.createOperation(ctx.topic('bookings'), 'add-thing', { name: name.trim(), opens, closes, slotMinutes: slot_minutes });
	return { added: 1 };
}

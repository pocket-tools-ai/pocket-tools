function minutesOf(time) {
	const [hours, minutes] = time.split(':').map(Number);
	return hours * 60 + minutes;
}

export function validate(op) {
	const { name, opens, closes, slotMinutes } = op.payload;
	// Closing at 00:00 is at the end of the day.
	const closesAt = minutesOf(closes) || 24 * 60;
	return name.trim().length > 0 && minutesOf(opens) + slotMinutes <= closesAt;
}

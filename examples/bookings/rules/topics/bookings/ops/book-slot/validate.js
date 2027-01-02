// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

function minutesOf(time) {
	const [hours, minutes] = time.split(':').map(Number);
	return hours * 60 + minutes;
}

function hasSlotAt({ opens, closes, slotMinutes }, start) {
	const sinceOpening = minutesOf(start) - minutesOf(opens);
	const closesAt = minutesOf(closes) || 24 * 60;
	return sinceOpening >= 0 && sinceOpening % slotMinutes === 0 && minutesOf(start) + slotMinutes <= closesAt;
}

// Whether someone has already booked it is not for this rule, which cannot see
// it: the page works out whose each slot is.
export function validate(op, ctx) {
	const { thing, day, start } = op.payload;
	const { type, payload } = ctx.get(thing);
	return type === 'add-thing' && isDay(day) && hasSlotAt(payload, start);
}

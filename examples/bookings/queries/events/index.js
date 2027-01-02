// Only what the person has booked: what the others have is nothing of theirs to attend to.
export function query({ from, to }, ctx) {
	const me = ctx.me();
	const mine = ctx.query('slots-booked').bookings.filter(({ author, holder, day }) => author === me && holder === me && day >= from && day <= to);
	return { events: mine.map(({ hash, thing, day, start }) => ({ id: hash, title: thing.name, day, start, end: endOf(thing, start) })) };
}

// There is no 24:00 in an end.
function endOf({ slotMinutes }, start) {
	const [hours, minutes] = start.split(':').map(Number);
	const end = Math.min(hours * 60 + minutes + slotMinutes, 24 * 60 - 1);
	return [Math.floor(end / 60), end % 60].map(part => String(part).padStart(2, '0')).join(':');
}

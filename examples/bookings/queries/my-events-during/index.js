export function query({ day, startsAt, endsAt }, ctx) {
	// What lasts all day is left out: a birthday, or milk that expires, does not
	// keep anyone from doing the washing.
	const isDuring = ({ start, end }) => {
		if (!start) return false;
		const eventStart = minutesOf(start);
		const eventEnd = end ? minutesOf(end) : eventStart;
		return eventStart < endsAt && (eventEnd > startsAt || eventStart >= startsAt);
	};
	// One that failed has no output.
	return ctx
		.queryTools('events', { from: day, to: day })
		.flatMap(({ tool, output }) => (output?.events ?? []).map(event => ({ ...event, from: tool.name })))
		.filter(event => event.day === day && isDuring(event));
}

function minutesOf(time) {
	const [hours, minutes] = time.split(':').map(Number);
	return hours * 60 + minutes;
}

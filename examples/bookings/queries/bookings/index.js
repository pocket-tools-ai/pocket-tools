export function query({ from, to, resource, mine }, ctx) {
	const { me, profiles } = ctx.query('people');
	const asked = ({ author, holder, thing, day }) =>
		author === holder && day >= from && day <= to && (resource === undefined || thing.hash === resource) && (mine === undefined || (author === me) === mine);
	return {
		bookings: ctx.query('slots-booked').bookings.filter(asked).map(({ hash, author, thing, day, start }) => ({
			id: hash,
			resource: thing.hash,
			title: thing.name,
			day,
			start,
			end: endOf(thing, start),
			by: profiles[author]?.name ?? '',
			by_the_person: author === me,
		})),
	};
}

// There is no 24:00 in an end.
function endOf({ slotMinutes }, start) {
	const [hours, minutes] = start.split(':').map(Number);
	const end = Math.min(hours * 60 + minutes + slotMinutes, 24 * 60 - 1);
	return [Math.floor(end / 60), end % 60].map(part => String(part).padStart(2, '0')).join(':');
}

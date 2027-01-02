// Days are text, `2026-03-14`: they sort and compare as they are, and no time
// zone moves them. A Date is only to count with and for the screen, at noon, so
// a change of hour never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

// As Framework7's calendar counts days.
export const startOf = day => new Date(`${day}T00:00:00`);

export const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

export const today = () => dayOf(new Date());

export function daysAfter(day, count) {
	const date = dateOf(day);
	date.setDate(date.getDate() + count);
	return dayOf(date);
}

/** From 1, Monday, to 7, Sunday. */
export const weekdayOf = day => dateOf(day).getDay() || 7;

export const WEEKDAYS = [
	{ weekday: 1, short: 'dl', name: 'dilluns' },
	{ weekday: 2, short: 'dt', name: 'dimarts' },
	{ weekday: 3, short: 'dc', name: 'dimecres' },
	{ weekday: 4, short: 'dj', name: 'dijous' },
	{ weekday: 5, short: 'dv', name: 'divendres' },
	{ weekday: 6, short: 'ds', name: 'dissabte' },
	{ weekday: 7, short: 'dg', name: 'diumenge' },
];

const capitalized = text => text[0].toUpperCase() + text.slice(1);

export const monthTitle = month =>
	capitalized(dateOf(`${month}-01`).toLocaleDateString('ca', { month: 'long', year: 'numeric' }));

export const longDay = day => dateOf(day).toLocaleDateString('ca', { weekday: 'long', day: 'numeric', month: 'long' });

export const shortDay = day => dateOf(day).toLocaleDateString('ca', { day: 'numeric', month: 'short' });

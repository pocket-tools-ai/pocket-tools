// Days are text, `2026-03-14`: they sort and compare as they are, and no time
// zone moves them. A Date is only for the screen, at noon, so a change of hour
// never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

export const today = () => dayOf(new Date());

export function daysAfter(day, count) {
	const date = dateOf(day);
	date.setDate(date.getDate() + count);
	return dayOf(date);
}

const daysFromToday = day => Math.round((dateOf(day) - dateOf(today())) / 864e5);

// They start today and not on a Monday, so that none of them has gone by.
export function weekWith(day) {
	const first = daysAfter(today(), Math.floor(daysFromToday(day) / 7) * 7);
	return [0, 1, 2, 3, 4, 5, 6].map(count => daysAfter(first, count));
}

export const capitalized = text => text[0].toUpperCase() + text.slice(1);

export const numberOf = day => dateOf(day).getDate();

export const shortWeekday = day => dateOf(day).toLocaleDateString('ca', { weekday: 'short' }).replace('.', '');

export const monthTitle = day => capitalized(dateOf(day).toLocaleDateString('ca', { month: 'long', year: 'numeric' }));

export const longDay = day => dateOf(day).toLocaleDateString('ca', { weekday: 'long', day: 'numeric', month: 'long' });

export const nearDay = day => ['avui', 'demà'][daysFromToday(day)] ?? longDay(day);

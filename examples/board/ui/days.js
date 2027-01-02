// Days are text, `2026-03-14`: they sort and compare as they are, and no time
// zone moves them. A Date is only for the screen, at noon, so a change of hour
// never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

const daysUntil = day => Math.round((dateOf(day) - dateOf(dayOf(new Date()))) / 864e5);

export const isPast = day => daysUntil(day) < 0;

export function shownDay(day) {
	const days = daysUntil(day);
	if (days === -1) return 'Ahir';
	if (days === 0) return 'Avui';
	if (days === 1) return 'Demà';
	// Without the year, a day is the nearest one of that name.
	const isWithinTenMonths = Math.abs(days) < 300;
	return dateOf(day).toLocaleDateString('ca', { day: 'numeric', month: 'long', ...(!isWithinTenMonths && { year: 'numeric' }) });
}

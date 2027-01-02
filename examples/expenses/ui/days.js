// Days are text, `2026-03-14`: they sort and compare as they are, and no time
// zone moves them. A Date is only for the screen, at noon, so a change of hour
// never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

export const today = () => dayOf(new Date());

function yesterday() {
	const date = new Date();
	date.setDate(date.getDate() - 1);
	return dayOf(date);
}

const capitalized = text => text[0].toUpperCase() + text.slice(1);

export function shownDay(day) {
	if (day === today()) return 'Avui';
	if (day === yesterday()) return 'Ahir';
	const isThisYear = day.slice(0, 4) === today().slice(0, 4);
	return capitalized(
		dateOf(day).toLocaleDateString('ca', { weekday: 'long', day: 'numeric', month: 'long', ...(!isThisYear && { year: 'numeric' }) }),
	);
}

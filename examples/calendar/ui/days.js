// Days are text, `2026-03-14`, and months `2026-03`: they sort and compare as
// they are, and no time zone moves them. A Date is only for the screen, at
// noon, so a change of hour never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

// As Framework7's calendar counts days.
export const startOf = day => new Date(`${day}T00:00:00`);

export const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

export const today = () => dayOf(new Date());

const capitalized = text => text[0].toUpperCase() + text.slice(1);

export const monthTitle = month =>
	capitalized(dateOf(`${month}-01`).toLocaleDateString('ca', { month: 'long', year: 'numeric' }));

export const longDay = day =>
	capitalized(dateOf(day).toLocaleDateString('ca', { weekday: 'long', day: 'numeric', month: 'long' }));

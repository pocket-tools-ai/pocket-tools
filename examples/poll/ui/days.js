// Days are text, `2026-03-14`: they sort and compare as they are, and no time
// zone moves them. A Date is only for the screen, at noon, so a change of hour
// never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

export const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

export const today = () => dayOf(new Date());

export const capitalized = text => text[0].toUpperCase() + text.slice(1);

export const monthTitle = date => capitalized(date.toLocaleDateString('ca', { month: 'long', year: 'numeric' }));

export const dayWithWeekday = day =>
	dateOf(day).toLocaleDateString('ca', { weekday: 'long', day: 'numeric', month: 'long' });

/** `el 14 de març`, but `l’1 de març` and `l’11`. */
export function dayWithArticle(day) {
	const article = ['01', '11'].includes(day.slice(-2)) ? 'l’' : 'el ';
	return article + dateOf(day).toLocaleDateString('ca', { day: 'numeric', month: 'long' });
}

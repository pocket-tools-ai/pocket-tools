// Days are text, `2026-03-14`: they sort and compare as they are, and no time
// zone moves them. A Date is only for the screen, at noon, so a change of hour
// never lands on another day.
const dateOf = day => new Date(`${day}T12:00:00`);

const dayOf = date =>
	[date.getFullYear(), date.getMonth() + 1, date.getDate()].map(part => String(part).padStart(2, '0')).join('-');

const today = () => dayOf(new Date());

const daysUntil = day => Math.round((dateOf(day) - dateOf(today())) / 864e5);

const DAYS_THAT_ARE_SOON = 3;
export const isPast = day => daysUntil(day) < 0;
export const isSoonOrPast = day => daysUntil(day) <= DAYS_THAT_ARE_SOON;

// `el 14 de març`, but `l’1 de març` and `l’11`. Without the year, it is the
// nearest day of that name.
function dayWithArticle(day) {
	const article = ['01', '11'].includes(day.slice(-2)) ? 'l’' : 'el ';
	const isWithinTenMonths = Math.abs(daysUntil(day)) < 300;
	return article + dateOf(day).toLocaleDateString('ca', { day: 'numeric', month: 'long', ...(!isWithinTenMonths && { year: 'numeric' }) });
}

export function expiryText(day) {
	const days = daysUntil(day);
	if (days < -30) return `Va caducar ${dayWithArticle(day)}`;
	if (days < -1) return `Va caducar fa ${-days} dies`;
	if (days === -1) return 'Va caducar ahir';
	if (days === 0) return 'Caduca avui';
	if (days === 1) return 'Caduca demà';
	if (days < 7) return `Caduca d’aquí a ${days} dies`;
	return `Caduca ${dayWithArticle(day)}`;
}

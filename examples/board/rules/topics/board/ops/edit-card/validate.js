const isChangeOf = (card, { type, payload }) => (type === 'edit-card' || type === 'move-card') && payload.card === card;

// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

export function validate(op, ctx) {
	const { card, title, notes, due, after } = op.payload;
	if ([title, notes].some(text => typeof text === 'string' && text.trim().length === 0)) return false;
	if (typeof due === 'string' && !isDay(due)) return false;
	if (ctx.get(card).type !== 'add-card') return false;
	return after === undefined || isChangeOf(card, ctx.get(after));
}

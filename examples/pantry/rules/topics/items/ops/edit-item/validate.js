// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

function isChangeOf(item, { type, payload }) {
	return (type === 'edit-item' || type === 'change-quantity') && payload.item === item;
}

export function validate(op, ctx) {
	const { item, name, expires, after } = op.payload;
	if (name !== undefined && name.trim().length === 0) return false;
	if (typeof expires === 'string' && !isDay(expires)) return false;
	if (ctx.get(item).type !== 'add-item') return false;
	return after === undefined || isChangeOf(item, ctx.get(after));
}

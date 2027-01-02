// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

function isChangeOf(habit, { type, payload }) {
	return ['edit-habit', 'plan-weekday', 'mark-day'].includes(type) && payload.habit === habit;
}

export function validate(op, ctx) {
	const { habit, from, after } = op.payload;
	if (!isDay(from) || ctx.get(habit).type !== 'add-habit') return false;
	return after === undefined || isChangeOf(habit, ctx.get(after));
}

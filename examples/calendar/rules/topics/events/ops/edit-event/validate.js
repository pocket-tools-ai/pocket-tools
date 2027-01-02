// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

// Two people may each change one of the times: that they still fit together
// is for the page to show, not for a rule that sees only this edit.
export function validate(op, ctx) {
	const { event, title, day } = op.payload;
	if (title !== undefined && title.trim().length === 0) return false;
	if (day !== undefined && !isDay(day)) return false;
	return ctx.get(event).type === 'add-event';
}

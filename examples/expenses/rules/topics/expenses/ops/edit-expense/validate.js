// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

// "Pere" and "Pere " would be two people who look the same.
const isTidy = person => !/^name:\s|\s$/.test(person);

export function validate(op, ctx) {
	const { expense, title = 'as it was', payer = '', among = [], day, after } = op.payload;
	if (title.trim().length === 0 || ![payer, ...among].every(isTidy)) return false;
	if (day !== undefined && !isDay(day)) return false;
	if (ctx.get(expense).type !== 'add-expense') return false;
	if (after === undefined) return true;
	const earlier = ctx.get(after);
	return earlier.type === 'edit-expense' && earlier.payload.expense === expense;
}

// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

// "Pere" and "Pere " would be two people who look the same.
const isTidy = person => !/^name:\s|\s$/.test(person);

export function validate(op, ctx) {
	const { from, to, day, after } = op.payload;
	if (from === to || !isTidy(from) || !isTidy(to) || !isDay(day)) return false;
	return after === undefined || ctx.get(after).type === 'add-payment';
}

// No Date in a rule: every device must answer the same, whatever its own.
function isDay(day) {
	const [year, month, date] = day.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

export function validate(op) {
	const { title, day, start, end } = op.payload;
	const timesHold = end === undefined || (start !== undefined && start <= end);
	return title.trim().length > 0 && isDay(day) && timesHold;
}

// No Date in a rule: every device must answer the same, whatever its own.
function isDay(text) {
	if (!/^\d{4}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])$/.test(text)) return false;
	const [year, month, date] = text.split('-').map(Number);
	const leap = (year % 4 === 0 && year % 100 !== 0) || year % 400 === 0;
	return date <= [31, leap ? 29 : 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31][month - 1];
}

export function validate(op) {
	const { question, kind, options } = op.payload;
	const texts = options.map(option => option.trim());
	if (question.trim().length === 0 || texts.includes('')) return false;
	if (new Set(texts).size < texts.length) return false;
	return kind === 'text' || options.every(isDay);
}

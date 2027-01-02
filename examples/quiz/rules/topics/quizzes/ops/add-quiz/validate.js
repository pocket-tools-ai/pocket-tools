const isBlank = text => text.trim().length === 0;

const isPlayable = ({ text, answers, right }) =>
	!isBlank(text) &&
	!answers.some(isBlank) &&
	new Set(answers.map(answer => answer.trim())).size === answers.length &&
	right < answers.length;

export function validate(op) {
	return !isBlank(op.payload.title) && op.payload.questions.every(isPlayable);
}

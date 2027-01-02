const isBlank = text => text.trim().length === 0;

// As in `add-quiz`: a rule cannot import.
const isPlayable = ({ text, answers, right }) =>
	!isBlank(text) &&
	!answers.some(isBlank) &&
	new Set(answers.map(answer => answer.trim())).size === answers.length &&
	right < answers.length;

export function validate(op, ctx) {
	const { quiz, title, questions } = op.payload;
	const edited = ctx.get(quiz);
	return (
		edited.type === 'add-quiz' &&
		edited.author === op.author &&
		(title === undefined || !isBlank(title)) &&
		(questions === undefined || questions.every(isPlayable))
	);
}

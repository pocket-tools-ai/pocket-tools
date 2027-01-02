export function validate(op, ctx) {
	const quiz = ctx.get(op.payload.quiz);
	return quiz.type === 'add-quiz' && quiz.author === op.author;
}

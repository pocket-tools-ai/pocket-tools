export function query(_input, ctx) {
	return { quizzes: ctx.query('all-quizzes').reverse().map(({ title, questions }) => ({ title, questions })) };
}

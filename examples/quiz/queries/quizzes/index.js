export function query({ by_the_person }, ctx) {
	const me = ctx.me();
	const quizzes = ctx.query('all-quizzes').map(({ hash, author, title, questions, results }) => ({ id: hash, title, questions: questions.length, played: results.length, by_the_person: author === me }));
	return { quizzes: quizzes.filter(quiz => by_the_person === undefined || quiz.by_the_person === by_the_person) };
}
